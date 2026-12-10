use base64::{engine::general_purpose::STANDARD, Engine as _};
use clap::{Parser, Subcommand};
use image::{imageops::FilterType, ImageBuffer, Rgba, RgbaImage};
use std::collections::{BTreeSet, HashMap};
use std::error::Error;
use std::fs;
use std::process;

const PREFIX: &str = "hatake-icon:";

#[derive(Parser)]
#[command(name = "icon_tool")]
#[command(about = "32x32 独自バイナリアイコン エンコーダ/デコーダ")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// hatake-icon: テキストからPNG画像を生成
    Decode {
        /// 入力テキストファイルパス
        #[arg(short, long)]
        input: String,
        /// 出力PNGファイルパス
        #[arg(short, long)]
        output: String,
    },
    /// PNG画像から hatake-icon: テキストを生成
    Encode {
        /// 入力PNGファイルパス
        #[arg(short, long)]
        input: String,
        /// 出力テキストファイルパス
        #[arg(short, long)]
        output: String,
        /// 32x32以外の画像を自動的に32x32へ縮小する
        #[arg(short, long)]
        resize: bool,
    },
}

/// 32bit FNV-1a ハッシュを算出する
fn fnv1a_32(data: &[u8]) -> u32 {
    let mut hash: u32 = 0x811c9dc5;
    for &b in data {
        hash ^= b as u32;
        hash = hash.wrapping_mul(0x01000193);
    }
    hash
}

/// hatake-icon: プレフィックス付きBase64テキストを読み込み、32x32のPNG画像として保存する
pub fn decode_file_to_png(input_txt_path: &str, output_png_path: &str) -> Result<(), Box<dyn Error>> {
    let content = fs::read_to_string(input_txt_path)?;
    let trimmed = content.trim();

    // 先頭の "hatake-icon:" を検査し、取り除いた文字列を取得
    let Some(b64_part) = trimmed.strip_prefix(PREFIX) else {
        eprintln!("先頭がhatake-icon:のテキストデータを使用してください。");
        process::exit(1);
    };

    let raw = STANDARD.decode(b64_part.trim())?;

    if raw.len() != 695 {
        return Err(format!("不正なデータサイズです: {} bytes (期待値: 695)", raw.len()).into());
    }

    // 1. FNV-1aチェックサムの検証 (リトルエンディアン)
    let expected_hash = u32::from_le_bytes(raw[691..695].try_into()?);
    let actual_hash = fnv1a_32(&raw[0..691]);

    if expected_hash != actual_hash {
        return Err(format!(
            "チェックサムが一致しません: {:#x} != {:#x}",
            actual_hash, expected_hash
        )
        .into());
    }

    // 2. ヘッダとパレットの読み込み
    let (version, width, height) = (raw[0], raw[1] as u32, raw[2] as u32);
    if (version, width, height) != (1, 32, 32) {
        return Err("サポートされていないヘッダ仕様です".into());
    }

    let mut palette = [[0u8; 3]; 16];
    for i in 0..16 {
        let offset = 3 + i * 3;
        palette[i] = [raw[offset], raw[offset + 1], raw[offset + 2]];
    }

    let mask_bytes = &raw[51..179];
    let pixel_bytes = &raw[179..691];

    // 3. 画像の復元
    let mut img: RgbaImage = ImageBuffer::new(width, height);

    for row in 0..height {
        let y = (height - 1) - row; // ボトムアップ配置
        for col in 0..(width / 8) {
            let m_byte = mask_bytes[(row * 4 + col) as usize];
            for bit in 0..8u32 {
                let x = col * 8 + bit;
                let is_opaque = (m_byte >> bit) & 1; // LSBファースト

                if is_opaque == 0 {
                    img.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                } else {
                    let idx = (row * width + x) as usize;
                    let p_byte = pixel_bytes[idx / 2];
                    let color_idx = if idx % 2 == 0 {
                        p_byte & 0x0F
                    } else {
                        p_byte >> 4
                    } as usize;
                    let [r, g, b_val] = palette[color_idx];
                    img.put_pixel(x, y, Rgba([r, g, b_val, 255]));
                }
            }
        }
    }

    img.save(output_png_path)?;
    println!("デコード完了: {} -> {}", input_txt_path, output_png_path);
    Ok(())
}

/// メディアンカット法により最大16色のパレットを自動生成する
fn build_median_cut_palette(img: &RgbaImage) -> [[u8; 3]; 16] {
    let mut opaque_colors: Vec<[u8; 3]> = Vec::new();
    for Rgba([r, g, b, a]) in img.pixels() {
        if *a >= 128 {
            opaque_colors.push([*r, *g, *b]);
        }
    }

    let mut palette = [[0u8; 3]; 16];
    if opaque_colors.is_empty() {
        return palette;
    }

    // すでに16色以下の場合は減色せずそのままパレット化（可逆性維持）
    let unique_colors: BTreeSet<[u8; 3]> = opaque_colors.iter().copied().collect();
    if unique_colors.len() <= 16 {
        for (i, rgb) in unique_colors.into_iter().enumerate() {
            palette[i] = rgb;
        }
        return palette;
    }

    // 初期バケットに全不透明ピクセルを格納
    let mut buckets: Vec<Vec<[u8; 3]>> = vec![opaque_colors];

    while buckets.len() < 16 {
        let mut best_idx: Option<usize> = None;
        let mut max_range: u8 = 0;
        let mut split_channel: usize = 0;

        for (i, bucket) in buckets.iter().enumerate() {
            if bucket.len() < 2 {
                continue;
            }
            for ch in 0..3 {
                let mut min_v = 255u8;
                let mut max_v = 0u8;
                for c in bucket {
                    if c[ch] < min_v {
                        min_v = c[ch];
                    }
                    if c[ch] > max_v {
                        max_v = c[ch];
                    }
                }
                let span = max_v - min_v;
                if span > max_range {
                    max_range = span;
                    best_idx = Some(i);
                    split_channel = ch;
                }
            }
        }

        let Some(idx) = best_idx else { break };
        if max_range == 0 {
            break;
        }

        let mut target = buckets.swap_remove(idx);
        target.sort_unstable_by_key(|c| c[split_channel]);
        let mid = target.len() / 2;
        let right = target.split_off(mid);
        buckets.push(target);
        buckets.push(right);
    }

    // 各バケットの平均色を代表色とする
    for (i, bucket) in buckets.into_iter().take(16).enumerate() {
        let n = bucket.len() as u64;
        let (mut sum_r, mut sum_g, mut sum_b) = (0u64, 0u64, 0u64);
        for [r, g, b] in bucket {
            sum_r += r as u64;
            sum_g += g as u64;
            sum_b += b as u64;
        }
        palette[i] = [
            ((sum_r + n / 2) / n) as u8,
            ((sum_g + n / 2) / n) as u8,
            ((sum_b + n / 2) / n) as u8,
        ];
    }

    palette
}

/// RGB値から最も近いパレットインデックス(0-15)を返す
fn nearest_palette_index(rgb: [u8; 3], palette: &[[u8; 3]; 16]) -> u8 {
    let mut best_idx = 0u8;
    let mut min_dist = u32::MAX;

    for (i, &[pr, pg, pb]) in palette.iter().enumerate() {
        let dr = rgb[0] as i32 - pr as i32;
        let dg = rgb[1] as i32 - pg as i32;
        let db = rgb[2] as i32 - pb as i32;
        let dist = (dr * dr + dg * dg + db * db) as u32;

        if dist < min_dist {
            min_dist = dist;
            best_idx = i as u8;
        }
    }
    best_idx
}

/// PNG画像を読み込み、hatake-icon: プレフィックス付きBase64テキストファイルへ保存する
pub fn encode_png_to_file(
    input_png_path: &str,
    output_txt_path: &str,
    auto_resize: bool,
) -> Result<(), Box<dyn Error>> {
    let mut img = image::open(input_png_path)?.to_rgba8();

    if img.dimensions() != (32, 32) {
        if auto_resize {
            img = image::imageops::resize(&img, 32, 32, FilterType::Lanczos3);
        } else {
            return Err(format!(
                "画像サイズは32x32である必要があります: {:?}（自動縮小する場合は -r を指定してください）",
                img.dimensions()
            )
            .into());
        }
    }

    // 1. メディアンカット法による動的パレット作成
    let palette = build_median_cut_palette(&img);
    let mut color_to_idx = HashMap::new();
    for (i, &rgb) in palette.iter().enumerate() {
        color_to_idx.entry(rgb).or_insert(i as u8);
    }

    let mut buf = Vec::with_capacity(695);

    // 2. ヘッダ (3 bytes)
    buf.extend_from_slice(&[0x01, 0x20, 0x20]);

    // 3. パレット (48 bytes)
    for rgb in &palette {
        buf.extend_from_slice(rgb);
    }

    // 4. マスク (128 bytes) & ピクセルデータ (512 bytes)
    let mut mask_bytes = [0u8; 128];
    let mut pixel_bytes = [0u8; 512];

    for row in 0..32u32 {
        let y = 31 - row; // ボトムアップ配置
        for col in 0..4u32 {
            for bit in 0..8u32 {
                let x = col * 8 + bit;
                let Rgba([r, g, b, a]) = *img.get_pixel(x, y);
                let idx = (row * 32 + x) as usize;

                let color_idx = if a >= 128 {
                    mask_bytes[(row * 4 + col) as usize] |= 1 << bit;
                    let rgb = [r, g, b];
                    *color_to_idx
                        .get(&rgb)
                        .unwrap_or(&nearest_palette_index(rgb, &palette))
                } else {
                    0
                };

                if idx % 2 == 0 {
                    pixel_bytes[idx / 2] |= color_idx & 0x0F;
                } else {
                    pixel_bytes[idx / 2] |= (color_idx & 0x0F) << 4;
                }
            }
        }
    }

    buf.extend_from_slice(&mask_bytes);
    buf.extend_from_slice(&pixel_bytes);

    // 5. FNV-1aチェックサム (4 bytes, リトルエンディアン)
    let checksum = fnv1a_32(&buf);
    buf.extend_from_slice(&checksum.to_le_bytes());

    let output_text = format!("{}{}", PREFIX, STANDARD.encode(&buf));
    fs::write(output_txt_path, output_text)?;
    println!("エンコード完了: {} -> {}", input_png_path, output_txt_path);
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Decode { input, output } => decode_file_to_png(&input, &output)?,
        Commands::Encode {
            input,
            output,
            resize,
        } => encode_png_to_file(&input, &output, resize)?,
    }

    Ok(())
}

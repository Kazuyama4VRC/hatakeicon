# ぽこぽこファームアイコン文字列作成

# お知らせ
現在は動作確認まで終了した作成途中の版です。

この後修正が発生する予定です。

# 概要
VRChatにある「ぽこぽこファーム ｜ PokoPoko Farm」のプロフィール用のアイコン文字列と画像ファイルの相互変換を行う。

ぽこぽこファームのURL: https://vrchat.com/home/world/wrld_ebe64485-d8f5-48fd-a21e-6f1df3c064bf/info

画像は32x32で16色のPNG画像です。<br>
エンコード時は画像サイズや色数が違っていても推奨画像に合わせた形式に変換します。<br>
アイコン文字列はぽこぽこファームのプロフィール画面よりExportしたものを使用します。

# 使用方法
```sh
Usage: hatakeicon.exe <COMMAND>

Commands:
  decode  hatake-icon: テキストからPNG画像を生成
  encode  PNG画像から hatake-icon: テキストを生成
  help    Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```
## 画像→アイコン文字列
```sh
PNG画像から hatake-icon: テキストを生成

Usage: hatakeicon.exe encode [OPTIONS] --input <INPUT> --output <OUTPUT>

Options:
  -i, --input <INPUT>    入力PNGファイルパス
  -o, --output <OUTPUT>  出力テキストファイルパス
  -r, --resize           32x32以外の画像を自動的に32x32へ縮小する
  -h, --help             Print help
```
## アイコン文字列→画像
```sh
hatake-icon: テキストからPNG画像を生成

Usage: hatakeicon.exe decode --input <INPUT> --output <OUTPUT>

Options:
  -i, --input <INPUT>    入力テキストファイルパス
  -o, --output <OUTPUT>  出力PNGファイルパス
  -h, --help             Print help
  ```


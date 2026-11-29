<p align="center">
  <img src="../../assets/banner.svg" alt="Jeumpa — predictive · concept · decision" width="100%">
</p>

<h1 align="center">Jeumpa</h1>

<p align="center"><b>小さな判断エンジン。CPU だけで動く。オフライン。サーバーもアカウントも不要。</b></p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.id.md">Indonesia</a> ·
  <a href="README.ace.md">Aceh</a> ·
  <a href="README.zh.md">中文</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.ja.md">日本語</a>
</p>

---

## これは何か

Jeumpa は状態（テキスト、市場の数値、画像）を受け取り、他のコードがそのまま使える形で返します。選択・スコア・確率、そして信頼度です。チャットボットではありません。文章は書きません。

モデルが見ていない入力には **「わかりません」** と答えます。それは失敗ではなく、正しい出力です。

## 厳しい上限

| 上限 | 値 | 状態 |
|---|---|---|
| コアモデル | 4000 万パラメータ以下 | フェーズ 1 以降テストで担保 |
| LLM なしの高速経路 | 8 GB CPU で 500 ms 未満 | 目標 |
| キャリブレーション | ECE < 0.15 | 目標 |
| ピークメモリ | 1.5 GB 未満 | 目標 |
| `jeumpa-core` 内のネットワーク | ゼロ | 担保済み |
| `unsafe` | v1 では使わない | 担保済み |

## 状態

フェーズ 0（基盤）はゲートを通過しました。それ以降はすべて計画です。

実測値、`runs/000-baseline/metrics.json` より：XOR タスク、2000 エポック、学習率 0.5、シード 42、17 パラメータ、最終ロス `4.83e-13`、最大絶対誤差 `8.34e-7`。

未計測：レイテンシ、メモリ、ECE、言語モデルの結果。`runs/` にない数値を引用しないこと。

## クイックスタート

```bash
cargo test                                      # テンソルと演算の数値テスト
cargo run -p jeumpa-core --example xor_baseline  # 指標を JSON で出力
./scripts/verify.sh                             # fmt + clippy + test
```

Rust stable が必要です。ネットワークには一切触れません。

## ロードマップ

1 フェーズにつき 1 ゲート。ゲート通過の条件は 5 つすべて：テストが緑、`runs/<セッション>/metrics.json` に数値、`USABLE.md` の執筆、所有者への説明、コミットメッセージへの数値記載。

| フェーズ | 内容 | ゲート |
|---|---|---|
| 0 · 基盤 | テンソル、演算、Linear/MLP、XOR、runner の骨組み | **通過** |
| 1 · Transformer | attention、multi-head、RoPE、文字レベル言語モデル、`replay.rs` | 未着手 |
| 2 · 量子化 | Q4_0 逆量子化、三値カーネル、3 形式の比較 | 未着手 |
| 3 · 判断エンジン | choice · score · noul ヘッド、温度スケーリング、conformal、棄権、文字系ルータ、ONNX ローダ | 未着手 |
| 4 · NCM | 残差 VQ トークナイザ、ブロック対角生成器、12 ステップサンプラ、Rust 推論 | 未着手 |
| 5 · 階層 | 中間層のコードを読むヘッド、conformal による早期終了 | 未着手 |
| 6 · 市場 | Kronos-small の移植、バックテスタ、リーク防止テスト、リスクゲート | 未着手 |
| 7 · 配信 | OpenAI 互換の axum API、ONNX 書き出し、WASM | 未着手 |
| 8 · エージェント | サンドボックス内のツールループ、diff レビュー、監査ログ | 未着手 |

項目ごとの詳細：[`TODO.md`](../../TODO.md)。ゲート基準：[`docs/criteria.md`](../criteria.md)。

## リポジトリ構成

```
crates/jeumpa-core/      テンソル · 演算 · 量子化 · 決定性
crates/jeumpa-decide/    判断ヘッド · キャリブレーション · conformal · ルータ
crates/jeumpa-ncm/       トークナイザ + 生成器（推論）
crates/jeumpa-market/    Kronos · バックテスタ · リスクゲート
crates/jeumpa-serve/     OpenAI 互換 API · CLI · WASM
train/                   Python はここだけ（ADR-0002）
docs/                    アーキテクチャ · 設計 · 基準 · ADR · i18n
configs/ schemas/        モデルとデータの設定 · JSON スキーマ
runs/                    実験ごとに 1 ディレクトリ、数値のみ
assets/ scripts/         図版 · bench.sh · verify.sh · sync-remotes.sh
```

## ルール

- コアは Rust。Python は `train/` のみ。両者の契約は ONNX。
- `runs/` に証拠がない数値は書かない。
- コア経路にネットワーク・サーバー・アカウントを持ち込まない。
- 実際のお金を扱わない。自動執行をしない。

すべてのルール：[`AGENTS.md`](../../AGENTS.md)。貢献の流れ：[`CONTRIBUTING.md`](../../CONTRIBUTING.md)。

## ライセンスとクレジット

Apache-2.0 — [`LICENSE`](../../LICENSE) を参照。

作者 **Mulky Malikul Dhaher**。Bungong Jeumpa、アチェの象徴の花。

---

*このファイルは [`README.md`](../../README.md) に対応します。食い違う場合は英語版が正です。*

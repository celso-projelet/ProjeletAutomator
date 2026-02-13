# Playwright Automation with Rust + Hugging Face Mistral

## Prerequisites

- Rust toolchain (`cargo`, `rustc`)
- Internet access on first run (to download Playwright browser binaries)
- Hugging Face token for Inference API (`HF_TOKEN`)

## Setup

```powershell
$env:HF_TOKEN = "hf_your_token_here"
cargo build
```

## Run

```powershell
cargo run
```

The app now runs a multi-site Playwright workflow with:
- Template loading from `templates.json`
- Parallel site automation tasks
- Hugging Face Mistral mapping/validation/correction suggestions
- Structured result output in the Leptos UI (`status`, `helpers`, `corrections`, per-site details)

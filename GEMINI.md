# Project Overview

This is a **Rust** automation project leveraging the `playwright` crate to perform headless browser interactions. It is designed to verify the Playwright setup by launching a Chromium browser, navigating to a sample URL, and retrieving page details.

## Key Technologies

*   **Language:** Rust (Edition 2024)
*   **Automation Framework:** `playwright` (v0.0.20)
*   **Async Runtime:** `tokio` (v1)

# Building and Running

## Prerequisites

Ensure the Rust toolchain is installed. The first run requires internet access to download Playwright browser binaries.

## Commands

*   **Build Project:**
    ```bash
    cargo build
    ```
*   **Run Automation:**
    ```bash
    cargo run
    ```
    *This command will initialize Playwright, download necessary browser assets if missing, and execute the automation script defined in `src/main.rs`.*

# Development Conventions

*   **Async/Await:** The project uses `tokio` as the asynchronous runtime. The `main` function is decorated with `#[tokio::main]`.
*   **Browser Management:**
    *   Initialize the driver with `playwright_rs::playwright()`.
    *   Ensure assets are ready with `.prepare()`.
    *   Use the `chromium` launcher (headless by default in current config) for browser instances.
*   **Error Handling:** The project uses standard `Result<(), Box<dyn Error>>` for main function error propagation.

# Architecture

*   **Entry Point:** `src/main.rs` contains the complete automation flow.
*   **Dependency Management:** Dependencies are managed in `Cargo.toml`.

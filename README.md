# 🎮 Palworld Save Rescue

**Palworld Save Rescue** is a modern, high-performance desktop application designed for managing, migrating, and remapping (*Save Swap*) **Palworld** save files (singleplayer, local co-op, and dedicated multiplayer servers).

![Version](https://img.shields.io/badge/version-0.1.2--hotfix-blue.svg)
![Platform](https://img.shields.io/badge/platform-Windows%20x64-brightgreen.svg)
![License](https://img.shields.io/badge/license-MIT-orange.svg)

---

## 🚀 Key Features

* **📦 Easy Local Export**: Automatic detection of local saves installed in `%localappdata%\Pal\Saved\SaveGames` and clean one-click `.zip` archiving.
* **🔁 Import & Player Remapping (Save Swap)**:
  * Migration of saves from **Local Co-op ➔ Dedicated Server** or from a host player to another account.
  * Complete management of detected player profiles (Keep, Remap, Duplicate/Clone, Do Not Import).
  * Flexible GUID resolution based on detected player list, manual GUID input, or **SteamID64**.
* **⚡ Ultra-Fast Binary Engine (< 0.01s)**: 
  * Direct byte-level replacement of 16-byte player GUIDs inside the decompressed binary stream of `Level.sav`.
  * Bypasses JSON parser crashes (`uesave`) caused by new binary `RawData` structures in Palworld v0.6+ / Tides of Terraria updates.
* **🔑 Integrated SteamID ➔ Player GUID Converter**:
  * Native calculation in Rust matching Unreal Engine's official `GetTypeHash` algorithm based on Google **CityHash64**.
* **🌐 Dedicated Server Export Mode**: Direct folder structure generation ready to drop into `SaveGames/0/` on a dedicated multiplayer server.
* **🛡️ Security & Automatic Backups**: Automatic safety backup created before any overwriting or file modification.

---

## 🛠️ Architecture & Technical Workflow

```mermaid
flowchart TD
    subgraph Input ["📦 1. SOURCE & ANALYSIS"]
        A[("📂 Zip / Save World")] -->|Unzip & Scan| B["🔍 Rust Scanner lib.rs"]
        B -->|Parse Player SAVs| C["👥 Player Profiles uesave"]
    end

    subgraph UI ["💻 2. UI CONFIGURATION"]
        C --> D["⚡ Svelte 5 Interface"]
        D -->|SteamID Validation| E["🔑 UE CityHash64 Engine"]
        E -->|Validated Mapping| F["📋 Remapping Matrix"]
    end

    subgraph Core ["🚀 3. RUST BINARY ENGINE"]
        F --> G["🔓 oozextract Decompressor"]
        G -->|Raw GVAS Stream| H["📄 Level.sav Uncompressed"]
        H -->|Direct 16-byte Patch| I["⚡ GUID Byte Swap"]
        I -->|Zlib 0x31 Compression| J["🔒 Final Level.sav"]
    end

    subgraph Output ["🎯 4. DEPLOYMENT"]
        J --> K[("💾 Local Save / Dedicated Server")]
    end

    classDef inputStyle fill:#1e293b,stroke:#3b82f6,stroke-width:2px,color:#f8fafc;
    classDef uiStyle fill:#1e1b4b,stroke:#818cf8,stroke-width:2px,color:#f8fafc;
    classDef coreStyle fill:#064e3b,stroke:#10b981,stroke-width:2px,color:#f8fafc;
    classDef outStyle fill:#0f172a,stroke:#38bdf8,stroke-width:2px,color:#f8fafc;

    class A,B,C inputStyle;
    class D,E,F uiStyle;
    class G,H,I,J coreStyle;
    class K outStyle;
```

### 1. Multi-Engine Decompression (`save_file.rs`)
Palworld utilizes two GVAS compression header types:
* `PlZ`: Standard Zlib compression (Types `0x31` and `0x32`).
* `PlM`: Proprietary **Oodle Kraken** compression (Type `0x31` header with `PlM` and block `0x8C`), introduced in Palworld v0.6+.

The app incorporates the native Rust **`oozextract`** library to decompress raw GVAS from `PlM` `Level.sav` maps, then re-encodes as standard `PlZ` type `0x31` (Deflate/Zlib), which Palworld reads natively without requiring external Oodle DLLs.

### 2. Direct Binary GUID Swap (`lib.rs`)
Rather than parsing `Level.sav` into massive JSON files (which fails due to unexpected binary `RawData` structures), the app locates each player's 16-byte binary GUID and performs direct byte-level substitution on the decompressed file. This preserves 100% of Unreal Engine's binary structures and executes in milliseconds.

### 3. SteamID64 ➔ GUID Converter (`steam_id_to_guid`)
On a Palworld dedicated server, a player's GUID is dynamically generated from their SteamID64 using Unreal Engine's internal string hashing algorithm:
$$\text{UE\_Hash} = (\text{Low32}(\text{CityHash64}(\text{SteamID}_{\text{UTF-16LE}})) + \text{High32}(\text{CityHash64}(\text{SteamID}_{\text{UTF-16LE}})) \times 23) \bmod 2^{32}$$

This 32-bit hash is formatted as an 8-character uppercase hexadecimal string followed by 24 zeroes (`000000000000000000000000`).

---

## 📚 Libraries & Technologies Used

### Backend (Rust / Tauri v2)
* **[Tauri v2](https://tauri.app/)** (`tauri`, `tauri-build`, `tauri-plugin-opener`): Fast, lightweight, and secure desktop application framework.
* **[oozextract](https://crates.io/crates/oozextract)** (`0.5`): Native Rust Oodle Kraken decompression engine for `PlM` streams.
* **[cityhasher](https://crates.io/crates/cityhasher)** (`0.1.0`): Pure Rust implementation of Google's CityHash64 algorithm to derive Steam GUIDs.
* **[flate2](https://crates.io/crates/flate2)** (`1.0`): Deflate/Zlib compression and decompression handling.
* **[zip](https://crates.io/crates/zip)** (`2.1`): ZIP archive creation and extraction.
* **[rfd](https://crates.io/crates/rfd)** (`0.15`): Native system file dialogs.
* **[walkdir](https://crates.io/crates/walkdir)** (`2`): Optimized recursive directory traversal.
* **[serde](https://crates.io/crates/serde)** & **[serde_json](https://crates.io/crates/serde_json)** (`1.0`): JSON serialization and deserialization.

### Frontend (Svelte 5 / Web)
* **[Svelte 5](https://svelte.dev/)**: Reactive UI framework leveraging the new `$state` runes.
* **[TypeScript](https://www.typescriptlang.org/)**: Static typing for web frontend logic.
* **[Vite](https://vitejs.dev/)**: Next-generation fast frontend bundler.
* **Vanilla CSS**: Custom styling system featuring subtle micro-animations, sleek dark mode, and glassmorphism visual effects.

### Supporting Tools
* **[uesave_cli](https://crates.io/crates/uesave_cli)** (Fork `DKingAlpha/palworld-uesave-rs`): Compiled binary bundled under `resources/uesave.exe` for initial player save parsing (`Players/[GUID].sav`).

---

## 🔗 Sources & References

1. **Palworld Save File Format**:
   * Documentation of `PlZ` and `PlM` GVAS headers derived from community analysis of Unreal Engine 5 save files.
2. **Community Reference Projects**:
   * **[cheahjs/palworld-save-tools](https://github.com/cheahjs/palworld-save-tools)**: Python tools for Palworld save parsing.
   * **[xNul/palworld-host-save-fix](https://github.com/xNul/palworld-host-save-fix)**: Reference script for Palworld host migration.
   * **[cheahjs/palworld-steam-id-to-player-uid](https://github.com/cheahjs/palworld-steam-id-to-player-uid)**: Reference for SteamID64 to PlayerUID conversion in Unreal Engine.
   * **[trumank/uesave](https://github.com/trumank/uesave)** & **[DKingAlpha/palworld-uesave-rs](https://github.com/DKingAlpha/palworld-uesave-rs)**: Rust CLI tools for Unreal Engine GVAS binary/JSON conversion.

---

## 📦 Building & Development

### Prerequisites
* **Node.js** (v18+) & **npm**
* **Rust** (toolchain `stable-x86_64-pc-windows-msvc`)
* **Tauri CLI** (`npm install -g @tauri-apps/cli`)

### Run in Development Mode
```bash
npm run tauri dev
```

### Build Production Release Packages (.exe & .msi)
```bash
npm run tauri build
```
The compiled installers will be located at:
`src-tauri/target/release/bundle/nsis/` and `src-tauri/target/release/bundle/msi/`.

---

## 📄 License

This project is licensed under the **MIT License**.

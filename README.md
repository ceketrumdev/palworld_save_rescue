# 🎮 Palworld Save Rescue

**Palworld Save Rescue** est une application desktop moderne et ultra-performante conçue pour la gestion, la migration et le remappage (*Save Swap*) de sauvegardes **Palworld** (parties solo, coop local, et serveurs dédiés multijoueur).

![Version](https://img.shields.io/badge/version-0.1.2--hotfix-blue.svg)
![Platform](https://img.shields.io/badge/platform-Windows%20x64-brightgreen.svg)
![License](https://img.shields.io/badge/license-MIT-orange.svg)

---

## 🚀 Fonctionnalités Principales

* **📦 Exportation Locale Facile** : Détection automatique des sauvegardes locales installées dans `%localappdata%\Pal\Saved\SaveGames` et archivation propre en `.zip` en un clic.
* **🔁 Importation & Remapping de Joueurs (Save Swap)** :
  * Migration de sauvegardes **Coop Locale ➔ Serveur Dédié** ou d'un joueur hôte vers un autre compte.
  * Gestion complète des profils de joueurs détectés (Conserver, Remapper, Dupliquer/Cloner, Ne pas importer).
  * Résolution des GUIDs basée soit sur la liste des joueurs détectés, soit sur un GUID manuel, soit sur un **SteamID64**.
* **⚡ Moteur Binaire Ultra-Rapide (< 0.01s)** : 
  * Remplacement direct des identifiants (GUIDs 16 octets) dans le flux binaire décompressé du fichier principal `Level.sav`.
  * Contourne les limitations et plantages du parser JSON (`uesave`) sur les sauvegardes Palworld v0.6+ / Tides of Terraria.
* **🔑 Convertisseur SteamID ➔ Player GUID Intégré** :
  * Calcul natif en Rust via l'algorithme officiel d'Unreal Engine (`GetTypeHash` basé sur **CityHash64** de Google).
* **🌐 Mode Export Serveur** : Génération directe de la structure de dossier prête à déposer dans `SaveGames/0/` d'un serveur dédié multijoueur.
* **🛡️ Sécurité & Backups** : Sauvegarde automatique de sécurité de vos fichiers avant tout écrasement ou modification.

---

## 🛠️ Architecture & Fonctionnement Technique

```mermaid
flowchart TD
    subgraph Input ["📦 1. SOURCE & ANALYSE"]
        A[("📂 Zip / Save World")] -->|Unzip & Scan| B["🔍 Scanner Rust lib.rs"]
        B -->|Parse Player SAVs| C["👥 Profils Joueurs uesave"]
    end

    subgraph UI ["💻 2. CONFIGURATION UI"]
        C --> D["⚡ Interface Svelte 5"]
        D -->|Validation SteamID| E["🔑 UE CityHash64 Engine"]
        E -->|Mapping Validé| F["📋 Matrice de Remapping"]
    end

    subgraph Core ["🚀 3. MOTEUR BINAIRE RUST"]
        F --> G["🔓 Décompression Oodle oozextract"]
        G -->|Flux GVAS Brut| H["📄 Level.sav Uncompressed"]
        H -->|Patch 16-octets Direct| I["⚡ Byte Swap GUIDs"]
        I -->|Compression Zlib 0x31| J["🔒 Level.sav Final"]
    end

    subgraph Output ["🎯 4. DÉPLOIEMENT"]
        J --> K[("💾 Sauvegarde Locale / Serveur Dédié")]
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

### 1. Décompression Multi-Moteur (`save_file.rs`)
Palworld utilise deux types d'en-têtes de compression GVAS :
* `PlZ` : Compression standard Zlib (Types `0x31` et `0x32`).
* `PlM` : Compression propriétaire **Oodle Kraken** (Type `0x31` avec en-tête `PlM` et bloc `0x8C`), introduite dans Palworld v0.6+.

L'application intègre le décompresseur natif **`oozextract`** pour extraire le GVAS brut des cartes `Level.sav` sous format `PlM`, puis ré-encorde en `PlZ` type `0x31` (Zlib standard), que le moteur du jeu lit nativement sans nécessiter la DLL propriétaire Oodle.

### 2. Remplacement Binaire des GUIDs (`lib.rs`)
Au lieu d'analyser `Level.sav` en JSON (ce qui échoue en raison des nouvelles structures de données binaire `RawData` inattendues), l'application identifie le GUID de 16 octets binaires de chaque joueur et effectue un remplacement octet par octet dans le fichier décompressé. Cela préserve la totalité de la structure binaire Unreal Engine et s'exécute en quelques millisecondes.

### 3. Convertisseur SteamID64 ➔ GUID (`steam_id_to_guid`)
Sur un serveur dédié Palworld, le GUID d'un joueur est généré dynamiquement à partir de son SteamID64 selon l'algorithme interne d'Unreal Engine :
$$\text{UE\_Hash} = (\text{Low32}(\text{CityHash64}(\text{SteamID}_{\text{UTF-16LE}})) + \text{High32}(\text{CityHash64}(\text{SteamID}_{\text{UTF-16LE}})) \times 23) \bmod 2^{32}$$

Ce hachage 32 bits est ensuite formaté en 8 caractères hexadécimaux majuscules complétés de 24 zéros (`000000000000000000000000`).

---

## 📚 Bibliothèques & Technologies Utilisées

### Backend (Rust / Tauri v2)
* **[Tauri v2](https://tauri.app/)** (`tauri`, `tauri-build`, `tauri-plugin-opener`) : Framework d'application desktop léger et sécurisé.
* **[oozextract](https://crates.io/crates/oozextract)** (`0.5`) : Moteur de décompression natif Rust pour les flux Oodle Kraken (`PlM`).
* **[cityhasher](https://crates.io/crates/cityhasher)** (`0.1.0`) : Implémentation Rust pure du hachage Google CityHash64 pour dériver les GUIDs Steam.
* **[flate2](https://crates.io/crates/flate2)** (`1.0`) : Gestion de la compression/décompression Deflate/Zlib.
* **[zip](https://crates.io/crates/zip)** (`2.1`) : Manipulation et extraction des archives ZIP.
* **[rfd](https://crates.io/crates/rfd)** (`0.15`) : Boîtes de dialogue natives du système de fichiers (*Native File Dialogs*).
* **[walkdir](https://crates.io/crates/walkdir)** (`2`) : Parcours récursif optimisé des dossiers de sauvegardes.
* **[serde](https://crates.io/crates/serde)** & **[serde_json](https://crates.io/crates/serde_json)** (`1.0`) : Sérialisation et désérialisation JSON.

### Frontend (Svelte 5 / Web)
* **[Svelte 5](https://svelte.dev/)** : Framework réactif UI utilisant les nouveaux `runes` (`$state`).
* **[TypeScript](https://www.typescriptlang.org/)** : Typage statique de l'application web.
* **[Vite](https://vitejs.dev/)** : Bundler frontend ultra-rapide.
* **CSS Vanilla** : Système de design customisé avec animations subtiles, mode sombre et effets glassmorphism.

### Outils Complémentaires
* **[uesave_cli](https://crates.io/crates/uesave_cli)** (Fork `DKingAlpha/palworld-uesave-rs`) : Binaire compilé inclus sous `resources/uesave.exe` pour le parsing initial des petits fichiers joueurs (`Players/[GUID].sav`).

---

## 🔗 Sources & Références

1. **Format des Sauvegardes Palworld** :
   * Documentation des en-têtes `PlZ` et `PlM` issues des analyses de la communauté sur le format GVAS d'Unreal Engine 5.
2. **Outils de référence de la communauté** :
   * **[cheahjs/palworld-save-tools](https://github.com/cheahjs/palworld-save-tools)** : Outils Python pour le parsing JSON des fichiers Palworld.
   * **[xNul/palworld-host-save-fix](https://github.com/xNul/palworld-host-save-fix)** : Script de référence pour la migration d'hôte Palworld.
   * **[cheahjs/palworld-steam-id-to-player-uid](https://github.com/cheahjs/palworld-steam-id-to-player-uid)** : Référence pour la conversion entre SteamID64 et PlayerUID dans Unreal Engine.
   * **[trumank/uesave](https://github.com/trumank/uesave)** & **[DKingAlpha/palworld-uesave-rs](https://github.com/DKingAlpha/palworld-uesave-rs)** : Outils CLI en Rust pour la conversion binaire/JSON des sauvegardes GVAS Unreal Engine.

---

## 📦 Compilation & Développement

### Prérequis
* **Node.js** (v18+) & **npm**
* **Rust** (toolchain `stable-x86_64-pc-windows-msvc`)
* **Tauri CLI** (`npm install -g @tauri-apps/cli`)

### Lancement en Mode Développement
```bash
npm run tauri dev
```

### Build des Exécutables de Production (.exe & .msi)
```bash
npm run tauri build
```
Les exécutables générés se trouvent dans :
`src-tauri/target/release/bundle/nsis/` et `src-tauri/target/release/bundle/msi/`.

---

## 📄 Licence

Ce projet est sous licence **MIT**.

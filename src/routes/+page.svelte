<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  // Tab State
  let activeTab = $state<'export' | 'import'>('export');

  // Local Saves State
  let localSaves = $state<any[]>([]);
  let loadingLocal = $state(false);
  let customSearchPath = $state("");

  // Wizard State
  let currentStep = $state(1);
  let selectedZipPath = $state("");
  let scanningZip = $state(false);
  let scanResult = $state<any>(null);

  // Remapping Choices
  interface MappingRow {
    source_guid: string;
    source_name: string;
    target_guid: string;
    action: 'remap' | 'duplicate' | 'keep' | 'delete';
    target_input_type: 'list' | 'steamid' | 'guid';
    steamid_input: string;
    guid_input: string;
    is_duplicate?: boolean; // Flag to identify cloned rows
  }
  let mappings = $state<MappingRow[]>([]);

  // Target Destination Configuration
  let targetSaveMode = $state<'overwrite' | 'create' | 'server_export'>('overwrite');
  let selectedLocalIndex = $state(0);
  let targetSteamId = $state("");
  let targetWorldGuid = $state("");
  let serverExportPath = $state("");

  // Operation Progress State
  let applyingSwap = $state(false);
  let swapSuccess = $state(false);
  let finalPath = $state("");
  let backupPath = $state("");
  let errorMsg = $state("");

  // Toast notifications
  let toastMsg = $state("");
  let toastType = $state<'info' | 'success' | 'error'>('info');
  let toastTimeout: any;

  function showToast(message: string, type: 'info' | 'success' | 'error' = 'info') {
    toastMsg = message;
    toastType = type;
    if (toastTimeout) clearTimeout(toastTimeout);
    toastTimeout = setTimeout(() => {
      toastMsg = "";
    }, 5000);
  }

  function generateRandomGuid() {
    return 'xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx'.replace(/[xy]/g, function(c) {
      let r = Math.random() * 16 | 0;
      let v = c === 'x' ? r : (r & 0x3 | 0x8);
      return v.toString(16).toUpperCase();
    });
  }

  // Load Local Saves
  async function loadLocalSaves() {
    loadingLocal = true;
    try {
      const saves = await invoke<any[]>("detect_saves");
      localSaves = saves;
      if (saves.length > 0) {
        // Prefill default target values for mapping step
        targetSteamId = saves[0].steam_id;
        targetWorldGuid = saves[0].folder_name;
      }
    } catch (err: any) {
      showToast("Erreur lors de la détection des sauvegardes locales: " + err, "error");
    } finally {
      loadingLocal = false;
    }
  }

  // Initialize
  onMount(() => {
    loadLocalSaves();
  });

  // Action: Export Save
  async function handleExportSave(save: any) {
    const defaultName = `Palworld_Save_${save.world_name.replace(/[^a-zA-Z0-9]/g, "_")}.zip`;
    try {
      const destPath = await invoke<string | null>("save_file_dialog", {
        title: "Enregistrer la sauvegarde exportée",
        defaultName: defaultName,
        filterName: "Archive ZIP (*.zip)",
        filterExts: ["zip"]
      });

      if (!destPath) return; // User canceled

      showToast("Création de l'archive ZIP en cours...", "info");
      await invoke("export_save", {
        worldPath: save.path,
        exportZipPath: destPath.endsWith(".zip") ? destPath : destPath + ".zip"
      });
      showToast("Sauvegarde exportée avec succès !", "success");
    } catch (err: any) {
      showToast("Échec de l'exportation: " + err, "error");
    }
  }

  let steamGuidMap = $state<Record<string, string>>({});

  async function updateSteamGuid(steamId: string) {
    const cleanId = steamId.trim();
    if (/^\d{17}$/.test(cleanId) && !steamGuidMap[cleanId]) {
      try {
        const guid = await invoke<string>("steam_id_to_guid", { steamId: cleanId });
        steamGuidMap[cleanId] = guid;
      } catch (e) {}
    }
  }

  // Convert SteamID64 to Palworld GUID via Rust backend
  function steamIdToGuid(steamId: string): string {
    const cleanId = steamId.trim();
    if (!/^\d{17}$/.test(cleanId)) return "";
    if (steamGuidMap[cleanId]) return steamGuidMap[cleanId];
    updateSteamGuid(cleanId);
    return "";
  }

  // Get Effective Target GUID for a mapping row
  function getEffectiveTargetGuid(row: MappingRow): string {
    if (row.action === 'delete') return '';
    if (row.action === 'keep') return row.source_guid;
    if (row.target_input_type === 'list') return row.target_guid;
    if (row.target_input_type === 'steamid') return steamIdToGuid(row.steamid_input);
    if (row.target_input_type === 'guid') return row.guid_input.trim();
    return '';
  }

  // Duplicate player row (add a clone mapping row)
  function duplicateRow(row: MappingRow) {
    mappings.push({
      source_guid: row.source_guid,
      source_name: `${row.source_name} (Copie)`,
      target_guid: "",
      action: "duplicate",
      target_input_type: "steamid",
      steamid_input: "",
      guid_input: "",
      is_duplicate: true
    });
  }

  // Remove a duplicated row from mappings
  function removeRow(index: number) {
    mappings.splice(index, 1);
  }

  // Select dedicated server folder
  async function handlePickServerExportDir() {
    try {
      const path = await invoke<string | null>("pick_directory", {
        title: "Sélectionner le dossier de destination pour le serveur dédié"
      });
      if (path) {
        serverExportPath = path;
      }
    } catch (err: any) {
      showToast("Erreur lors de la sélection du dossier: " + err, "error");
    }
  }

  // Action: Pick ZIP for Import
  async function handlePickZip() {
    try {
      const zipPath = await invoke<string | null>("pick_file", {
        title: "Sélectionner la sauvegarde ZIP à importer",
        filterName: "Archive ZIP (*.zip)",
        filterExts: ["zip"]
      });

      if (!zipPath) return;

      selectedZipPath = zipPath;
      scanningZip = true;
      scanResult = null;
      errorMsg = "";

      // Call scanner
      const result = await invoke<any>("import_and_scan_zip", { zipPath });
      scanResult = result;
      
      // Initialize player mappings
      mappings = result.players.map((p: any) => {
        const isCoopHost = p.guid === "00000000000000000000000000000001";
        return {
          source_guid: p.guid,
          source_name: p.nickname,
          target_guid: isCoopHost ? "" : p.guid,
          action: isCoopHost ? "remap" : "keep",
          target_input_type: "list",
          steamid_input: "",
          guid_input: ""
        };
      });
      
      currentStep = 2; // Advance to mapping step
      showToast("Archive scannée avec succès. Configurer le mapping.", "success");
    } catch (err: any) {
      errorMsg = err.toString();
      showToast("Échec de l'analyse du ZIP: " + err, "error");
    } finally {
      scanningZip = false;
    }
  }

  // Action: Apply Remap & Deploy
  async function handleApplyRemap() {
    applyingSwap = true;
    errorMsg = "";
    swapSuccess = false;

    const finalMappings = [];
    for (let i = 0; i < mappings.length; i++) {
      const row = mappings[i];
      let effectiveGuid = getEffectiveTargetGuid(row);
      if (row.target_input_type === 'steamid' && row.steamid_input.trim()) {
        try {
          effectiveGuid = await invoke<string>("steam_id_to_guid", { steamId: row.steamid_input });
        } catch (e) {}
      }
      
      if (row.action === 'remap' || row.action === 'duplicate') {
        if (!effectiveGuid) {
          showToast(`Veuillez entrer un identifiant valide pour le joueur "${row.source_name}".`, "error");
          applyingSwap = false;
          return;
        }
      }
      
      finalMappings.push({
        source_guid: row.source_guid,
        target_guid: effectiveGuid || row.source_guid,
        action: row.action
      });
    }

    // Determine target steam_id and world_guid
    let finalSteamId = targetSteamId;
    let finalWorldGuid = targetWorldGuid;

    if (targetSaveMode === 'overwrite') {
      const localSave = localSaves[selectedLocalIndex];
      if (localSave) {
        finalSteamId = localSave.steam_id;
        finalWorldGuid = localSave.folder_name;
      } else {
        showToast("Veuillez sélectionner une sauvegarde de destination valide.", "error");
        applyingSwap = false;
        return;
      }
    }

    if (targetSaveMode !== 'server_export') {
      if (!finalSteamId.trim() || !finalWorldGuid.trim()) {
        showToast("Le SteamID ou le GUID du Monde ne peuvent pas être vides.", "error");
        applyingSwap = false;
        return;
      }
    } else {
      if (!serverExportPath.trim()) {
        showToast("Veuillez sélectionner un dossier de destination pour le serveur.", "error");
        applyingSwap = false;
        return;
      }
      // Dedicated server GUID is typically the same as the source world
      finalWorldGuid = targetWorldGuid || (scanResult ? scanResult.temp_world_path.split(/[\\/]/).pop() : "") || generateRandomGuid().replace(/-/g, "");
    }

    try {
      showToast("Application du Swap et import en cours...", "info");
      
      const destination = await invoke<string>("apply_remap", {
        tempWorldPath: scanResult.temp_world_path,
        targetSteamId: finalSteamId,
        targetWorldGuid: finalWorldGuid,
        mappings: finalMappings,
        targetSaveMode,
        serverExportPath: targetSaveMode === 'server_export' ? serverExportPath : null
      });

      finalPath = destination;
      backupPath = targetSaveMode === 'server_export' ? "" : destination.replace(finalWorldGuid, `${finalWorldGuid}_backup_*`);
      swapSuccess = true;
      currentStep = 3;
      showToast("Sauvegarde traitée et déployée avec succès !", "success");
      loadLocalSaves(); // Refresh local list
    } catch (err: any) {
      errorMsg = err.toString();
      showToast("Échec de l'application: " + err, "error");
    } finally {
      applyingSwap = false;
    }
  }

  function resetWizard() {
    currentStep = 1;
    selectedZipPath = "";
    scanResult = null;
    mappings = [];
    serverExportPath = "";
    swapSuccess = false;
    errorMsg = "";
  }

  function formatTime(timestamp: number) {
    if (timestamp === 0) return "Inconnue";
    return new Date(timestamp * 1000).toLocaleString('fr-FR', {
      day: '2-digit',
      month: '2-digit',
      year: 'numeric',
      hour: '2-digit',
      minute: '2-digit'
    });
  }
</script>

<div class="app-layout">
  <!-- Toast Notification -->
  {#if toastMsg}
    <div class="toast {toastType}">
      <span class="icon">
        {#if toastType === 'success'}✓{:else if toastType === 'error'}⚠{:else}ℹ{/if}
      </span>
      <span class="message">{toastMsg}</span>
    </div>
  {/if}

  <header class="header">
    <div class="logo-area">
      <div class="logo-icon-container">
        <div class="pulse-ring"></div>
        <svg class="logo-svg" xmlns="http://www.w3.org/2000/svg" fill="none" viewBox="0 0 24 24" stroke-width="2.5" stroke="currentColor">
          <path stroke-linecap="round" stroke-linejoin="round" d="M9 12.75L11.25 15 15 9.75m-3-7.036A11.959 11.959 0 013.598 6 11.99 11.99 0 003 9.749c0 5.592 3.824 10.29 9 11.623 5.176-1.332 9-6.03 9-11.622 0-1.31-.21-2.57-.598-3.751h-.152c-3.196 0-6.1-1.248-8.25-3.285z" />
        </svg>
      </div>
      <h1>Palworld Save Rescue <span class="version-tag">v0.1.2-hotfix</span></h1>
    </div>
    <p class="subtitle">Utilitaire premium pour le transfert et le swap de sauvegardes coop locales</p>
  </header>

  <!-- Navigation Tab Bar -->
  <div class="tabs-nav">
    <button 
      class:active={activeTab === 'export'} 
      onclick={() => activeTab = 'export'}
    >
      <svg class="tab-svg" xmlns="http://www.w3.org/2000/svg" fill="none" viewBox="0 0 24 24" stroke-width="2" stroke="currentColor">
        <path stroke-linecap="round" stroke-linejoin="round" d="M3 16.5v2.25A2.25 2.25 0 005.25 21h13.5A2.25 2.25 0 0021 18.75V16.5m-13.5-9L12 3m0 0l4.5 4.5M12 3v13.5" />
      </svg>
      Exporter localement
    </button>
    <button 
      class:active={activeTab === 'import'} 
      onclick={() => activeTab = 'import'}
    >
      <svg class="tab-svg" xmlns="http://www.w3.org/2000/svg" fill="none" viewBox="0 0 24 24" stroke-width="2" stroke="currentColor">
        <path stroke-linecap="round" stroke-linejoin="round" d="M19.5 12c0-1.232-.046-2.453-.138-3.662a4.006 4.006 0 00-3.7-3.7 48.656 48.656 0 00-7.324 0 4.006 4.006 0 00-3.7 3.7c-.017.22-.032.441-.046.662M19.5 12l3-3m-3 3l-3-3m-12 3c0 1.232.046 2.453.138 3.662a4.006 4.006 0 003.7 3.7 48.656 48.656 0 007.324 0 4.006 4.006 0 003.7-3.7c.017-.22.032-.441.046-.662M4.5 12l-3 3m3-3l3 3" />
      </svg>
      Importer & Remapper (Save Swap)
    </button>
  </div>

  <main class="main-content">
    <!-- TAB 1: EXPORT MODULE -->
    {#if activeTab === 'export'}
      <div class="content-card">
        <div class="card-header">
          <h2>Mondes de jeu locaux détectés</h2>
          <button class="btn btn-secondary" onclick={loadLocalSaves} disabled={loadingLocal}>
            {#if loadingLocal}Actualisation...{:else}🔄 Actualiser{/if}
          </button>
        </div>

        <p class="description">
          L'application détecte automatiquement les mondes créés sur ce PC dans le dossier officiel de Palworld.
          Sélectionnez un monde pour l'archiver dans un fichier <code>.zip</code>.
        </p>

        {#if loadingLocal}
          <div class="loader-container">
            <div class="spinner"></div>
            <p>Recherche des sauvegardes en cours...</p>
          </div>
        {:else if localSaves.length === 0}
          <div class="empty-state">
            <svg class="empty-svg" xmlns="http://www.w3.org/2000/svg" fill="none" viewBox="0 0 24 24" stroke-width="1.5" stroke="currentColor">
              <path stroke-linecap="round" stroke-linejoin="round" d="M2.25 12.75V12A2.25 2.25 0 014.5 9.75h15A2.25 2.25 0 0121.75 12v.75m-8.69-6.44l-2.12-2.12a1.5 1.5 0 00-1.061-.44H4.5A2.25 2.25 0 002.25 6v12a2.25 2.25 0 002.25 2.25h15A2.25 2.25 0 0021.75 18V9a2.25 2.25 0 00-2.25-2.25h-5.379a1.5 1.5 0 01-1.06-.44z" />
            </svg>
            <p>Aucune sauvegarde locale valide n'a été détectée dans le dossier <code>%localappdata%\Pal\Saved\SaveGames</code>.</p>
            <p class="hint">Lancez le jeu et créez un monde coop local avant de l'exporter.</p>
          </div>
        {:else}
          <div class="save-list">
            {#each localSaves as save}
              <div class="save-item">
                <div class="save-details">
                  <div class="world-title">
                    <svg class="world-svg" xmlns="http://www.w3.org/2000/svg" fill="none" viewBox="0 0 24 24" stroke-width="2" stroke="currentColor">
                      <path stroke-linecap="round" stroke-linejoin="round" d="M12 21a9.004 9.004 0 008.716-6.747M12 21a9.004 9.004 0 01-8.716-6.747M12 21c2.485 0 4.5-4.03 4.5-9S14.485 3 12 3m0 18c-2.485 0-4.5-4.03-4.5-9S9.515 3 12 3m0 0a8.997 8.997 0 017.843 4.582M12 3a8.997 8.997 0 00-7.843 4.582m15.686 0A11.953 11.953 0 0112 10.5c-2.998 0-5.74-1.1-7.843-2.918m15.686 0A8.959 8.959 0 0121 12c0 .778-.099 1.533-.284 2.253m0 0A17.919 17.919 0 0112 16.5c-3.162 0-6.133-.815-8.716-2.247m0 0A9.015 9.015 0 013 12c0-.778.099-1.533.284-2.253" />
                    </svg>
                    <h3>{save.world_name}</h3>
                  </div>
                  <div class="meta-grid">
                    <span><strong>GUID du Monde:</strong> <code>{save.folder_name}</code></span>
                    <span><strong>Steam ID:</strong> <code>{save.steam_id}</code></span>
                    <span><strong>Dernière partie:</strong> {formatTime(save.last_modified)}</span>
                  </div>
                </div>
                <button class="btn btn-primary" onclick={() => handleExportSave(save)}>
                  <svg class="btn-svg" xmlns="http://www.w3.org/2000/svg" fill="none" viewBox="0 0 24 24" stroke-width="2.5" stroke="currentColor" style="width: 16px; height: 16px; margin-right: 4px;">
                    <path stroke-linecap="round" stroke-linejoin="round" d="M3 16.5v2.25A2.25 2.25 0 005.25 21h13.5A2.25 2.25 0 0021 18.75V16.5m-13.5-9L12 3m0 0l4.5 4.5M12 3v13.5" />
                  </svg>
                  Exporter en ZIP
                </button>
              </div>
            {/each}
          </div>
        {/if}
      </div>

    <!-- TAB 2: IMPORT & SWAP WIZARD -->
    {:else}
      <div class="content-card">
        <div class="wizard-stepper">
          <div class="step-indicator" class:completed={currentStep > 1} class:active={currentStep === 1}>
            <span class="step-num">1</span>
            <span class="step-label">Charger le ZIP</span>
          </div>
          <div class="step-line" class:filled={currentStep > 1}></div>
          <div class="step-indicator" class:completed={currentStep > 2} class:active={currentStep === 2}>
            <span class="step-num">2</span>
            <span class="step-label">Configurer le Swap</span>
          </div>
          <div class="step-line" class:filled={currentStep > 2}></div>
          <div class="step-indicator" class:completed={swapSuccess} class:active={currentStep === 3}>
            <span class="step-num">3</span>
            <span class="step-label">Succès</span>
          </div>
        </div>

        <!-- STEP 1: LOAD ZIP -->
        {#if currentStep === 1}
          <div class="wizard-step">
            <h3>Étape 1 : Sélectionnez l'archive ZIP à importer</h3>
            <p class="description">
              Cette archive doit provenir du PC de l'ancien hôte du jeu. L'application va y analyser les fichiers de joueurs
              pour identifier leurs GUIDs et pseudos.
            </p>

            {#if scanningZip}
              <div class="loader-container">
                <div class="spinner animate-pulse"></div>
                <p>Décompression temporaire et scan des fichiers joueurs en cours...</p>
                <span class="small-sub text-slate-400">Cette étape convertit les saves joueurs en JSON via uesave.</span>
              </div>
            {:else}
              <div class="drop-zone" onclick={handlePickZip}>
                <svg class="drop-svg" xmlns="http://www.w3.org/2000/svg" fill="none" viewBox="0 0 24 24" stroke-width="1.5" stroke="currentColor">
                  <path stroke-linecap="round" stroke-linejoin="round" d="M2.25 13.5h3.86a2.25 2.25 0 012.008 1.24l.885 1.77a2.25 2.25 0 002.007 1.24h1.98a2.25 2.25 0 002.007-1.24l.885-1.77a2.25 2.25 0 012.007-1.24h3.86m-18 0h18M2.25 13.5l1.631-8.156A2.25 2.25 0 016.084 3.75h11.832a2.25 2.25 0 012.203 1.594L21.75 13.5m-19.5 0v5.25c0 1.243 1.007 2.25 2.25 2.25h13.5c1.243 0 2.25-1.007 2.25-2.25v-5.25" />
                </svg>
                <span class="drop-title">Cliquez pour parcourir et charger le fichier ZIP</span>
                <span class="drop-subtitle">Extension .zip uniquement</span>
              </div>

              {#if errorMsg}
                <div class="error-banner">
                  <h4>Erreur lors de l'analyse :</h4>
                  <pre>{errorMsg}</pre>
                </div>
              {/if}
            {/if}
          </div>

        <!-- STEP 2: CONFIGURE SWAP MAPPING -->
        {:else if currentStep === 2}
          <div class="wizard-step">
            <h3>Étape 2 : Configurer le Mapping et la Gestion des Joueurs</h3>
            <p class="description">
              Gérez les identifiants de chaque joueur pour la migration. Vous pouvez également cloner la progression d'un joueur existant vers un nouveau compte ou préparer la sauvegarde pour un serveur dédié.
            </p>

            <div class="swap-form">
              <!-- Player Management Grid -->
              <div class="player-management-section">
                <h4>👥 Profils des joueurs détectés dans la sauvegarde</h4>
                <p class="section-help" style="font-size: 0.85rem; color: var(--text-muted); margin-bottom: 1rem;">
                  Configurez le remappage individuel ou dupliquez les données d'un joueur pour les associer à un nouveau compte.
                </p>
                
                <div class="table-wrapper" style="overflow-x: auto; margin-bottom: 2rem;">
                  <table class="players-table" style="width: 100%; border-collapse: collapse; text-align: left; font-size: 0.9rem;">
                    <thead>
                      <tr style="border-bottom: 2px solid var(--border-color); color: var(--text-muted);">
                        <th style="padding: 0.75rem;">Joueur Source</th>
                        <th style="padding: 0.75rem;">Action</th>
                        <th style="padding: 0.75rem;">Cible (Destination)</th>
                        <th style="padding: 0.75rem; text-align: center;">Actions</th>
                      </tr>
                    </thead>
                    <tbody>
                      {#each mappings as row, index}
                        <tr style="border-bottom: 1px solid var(--border-color); background: {row.is_duplicate ? 'rgba(37, 99, 235, 0.05)' : 'transparent'};">
                          <td style="padding: 0.75rem; vertical-align: middle;">
                            <div class="player-source-info" style="display: flex; flex-direction: column; gap: 0.2rem;">
                              <span class="player-name" style="font-weight: 600; color: #ffffff;">{row.source_name}</span>
                              <span class="player-guid-badge" style="font-size: 0.75rem; color: var(--text-muted);" title={row.source_guid}>
                                {row.source_guid === '00000000000000000000000000000001' ? '🛡️ HÔTE COOP' : `ID: ${row.source_guid.substring(0, 10)}...`}
                              </span>
                            </div>
                          </td>
                          <td style="padding: 0.75rem; vertical-align: middle;">
                            <div class="select-wrapper select-small" style="max-width: 150px;">
                              <select bind:value={row.action}>
                                <option value="keep">Conserver</option>
                                <option value="remap">Remapper</option>
                                <option value="duplicate">Dupliquer (Cloner)</option>
                                <option value="delete">Ne pas importer</option>
                              </select>
                            </div>
                          </td>
                          <td style="padding: 0.75rem; vertical-align: middle;">
                            {#if row.action === 'keep'}
                              <span class="muted-text" style="color: var(--text-muted); font-style: italic;">Conserver le GUID d'origine</span>
                            {:else if row.action === 'delete'}
                              <span class="error-text" style="color: var(--error); font-weight: 500;">Sera supprimé de l'import</span>
                            {:else}
                              <div class="target-config-block" style="display: flex; flex-direction: column; gap: 0.4rem;">
                                <div class="target-type-toggle" style="display: flex; gap: 0.8rem; font-size: 0.8rem; color: var(--text-muted);">
                                  <label class="radio-small" style="display: flex; align-items: center; gap: 0.2rem; cursor: pointer;">
                                    <input type="radio" value="list" bind:group={row.target_input_type} />
                                    Liste
                                  </label>
                                  <label class="radio-small" style="display: flex; align-items: center; gap: 0.2rem; cursor: pointer;">
                                    <input type="radio" value="steamid" bind:group={row.target_input_type} />
                                    SteamID64
                                  </label>
                                  <label class="radio-small" style="display: flex; align-items: center; gap: 0.2rem; cursor: pointer;">
                                    <input type="radio" value="guid" bind:group={row.target_input_type} />
                                    GUID
                                  </label>
                                </div>

                                {#if row.target_input_type === 'list'}
                                  <div class="select-wrapper select-small">
                                    <select bind:value={row.target_guid}>
                                      <option value="">-- Choisir un joueur local --</option>
                                      {#each scanResult.players.filter((p: any) => p.guid !== '00000000000000000000000000000001') as p}
                                        <option value={p.guid}>{p.nickname} ({p.guid.substring(0, 8)}...)</option>
                                      {/each}
                                    </select>
                                  </div>
                                {:else if row.target_input_type === 'steamid'}
                                  <input 
                                    type="text" 
                                    class="input-small"
                                    style="padding: 0.3rem 0.5rem; background: #0f172a; border: 1px solid var(--border-color); color: #ffffff; border-radius: 4px; font-size: 0.85rem;"
                                    placeholder="Ex: 76561198031234567" 
                                    bind:value={row.steamid_input} 
                                  />
                                  {#if row.steamid_input && !/^\d{17}$/.test(row.steamid_input)}
                                    <span class="help-error" style="font-size: 0.75rem; color: var(--error);">Doit contenir 17 chiffres</span>
                                  {/if}
                                {:else}
                                  <input 
                                    type="text" 
                                    class="input-small"
                                    style="padding: 0.3rem 0.5rem; background: #0f172a; border: 1px solid var(--border-color); color: #ffffff; border-radius: 4px; font-size: 0.85rem;"
                                    placeholder="Ex: 8AF3..." 
                                    bind:value={row.guid_input} 
                                  />
                                {/if}
                                
                                {#if getEffectiveTargetGuid(row)}
                                  <div class="effective-guid-display" style="font-size: 0.75rem; color: var(--text-code); font-family: monospace;">
                                    <span>➔ GUID calculé : {getEffectiveTargetGuid(row)}</span>
                                  </div>
                                {/if}
                              </div>
                            {/if}
                          </td>
                          <td style="padding: 0.75rem; vertical-align: middle; text-align: center;">
                            <div class="row-actions" style="display: flex; gap: 0.4rem; justify-content: center;">
                              <button 
                                type="button"
                                class="btn btn-secondary" 
                                style="padding: 0.3rem 0.6rem; font-size: 0.8rem;"
                                title="Dupliquer / Cloner la progression de ce joueur" 
                                onclick={() => duplicateRow(row)}
                              >
                                👥 Cloner
                              </button>
                              {#if row.is_duplicate}
                                <button 
                                  type="button"
                                  class="btn btn-secondary" 
                                  style="padding: 0.3rem 0.6rem; font-size: 0.8rem; background-color: #7f1d1d; border-color: #991b1b;"
                                  title="Supprimer cette copie" 
                                  onclick={() => removeRow(index)}
                                >
                                  ❌ Supprimer
                                </button>
                              {/if}
                            </div>
                          </td>
                        </tr>
                      {/each}
                    </tbody>
                  </table>
                </div>
              </div>

              <hr class="separator" />

              <!-- Destination Configuration -->
              <div class="form-group">
                <label>💾 Où stocker la sauvegarde importée ?</label>
                <div class="radio-group" style="display: flex; flex-direction: column; gap: 0.6rem; margin: 0.5rem 0;">
                  <label class="radio-label">
                    <input type="radio" name="saveMode" value="overwrite" bind:group={targetSaveMode} />
                    Écraser un monde local existant sur ce PC
                  </label>
                  <label class="radio-label">
                    <input type="radio" name="saveMode" value="create" bind:group={targetSaveMode} />
                    Créer un nouveau monde local sur ce PC
                  </label>
                  <label class="radio-label">
                    <input type="radio" name="saveMode" value="server_export" bind:group={targetSaveMode} />
                    Préparer un dossier prêt à déposer sur un Serveur Dédié (Multiplayer)
                  </label>
                </div>

                {#if targetSaveMode === 'overwrite'}
                  {#if localSaves.length === 0}
                    <p class="warning-text">Aucun monde local détecté. Veuillez choisir "Créer un nouveau monde" ou "Exporter pour Serveur".</p>
                  {:else}
                    <div class="select-wrapper">
                      <select bind:value={selectedLocalIndex}>
                        {#each localSaves as save, index}
                          <option value={index}>{save.world_name} ({save.folder_name.substring(0, 8)}...)</option>
                        {/each}
                      </select>
                    </div>
                  {/if}
                {:else if targetSaveMode === 'create'}
                  <div class="manual-destination">
                    <div class="input-pair">
                      <label for="destSteamId">Dossier SteamID (Votre AccountID Steam)</label>
                      <input type="text" id="destSteamId" placeholder="ex: 76561198031234567" bind:value={targetSteamId} />
                    </div>
                    <div class="input-pair">
                      <label for="destWorld">GUID du Nouveau Monde</label>
                      <div class="with-action">
                        <input type="text" id="destWorld" placeholder="GUID du monde" bind:value={targetWorldGuid} />
                        <button class="btn btn-secondary" onclick={() => targetWorldGuid = generateRandomGuid().replace(/-/g, "")}>Générer</button>
                      </div>
                    </div>
                  </div>
                {:else}
                  <div class="server-export-destination" style="display: flex; flex-direction: column; gap: 0.8rem; background: rgba(0,0,0,0.15); padding: 1rem; border-radius: 8px; border: 1px solid var(--border-color);">
                    <div class="input-pair">
                      <label>Dossier de destination (Où enregistrer les fichiers du serveur)</label>
                      <div class="with-action">
                        <input type="text" readonly placeholder="Sélectionner le dossier cible..." bind:value={serverExportPath} style="background-color: #0f172a;" />
                        <button class="btn btn-secondary" onclick={handlePickServerExportDir}>Parcourir...</button>
                      </div>
                    </div>
                    <div class="input-pair">
                      <label for="destWorldServer">GUID du Monde sur le serveur (Conserver par défaut)</label>
                      <input type="text" id="destWorldServer" placeholder="Laissez vide pour conserver le GUID d'origine du monde" bind:value={targetWorldGuid} />
                    </div>
                  </div>
                {/if}
              </div>
            </div>

            {#if errorMsg}
              <div class="error-banner">
                <h4>Échec de l'application :</h4>
                <pre>{errorMsg}</pre>
              </div>
            {/if}

            <div class="action-buttons">
              <button class="btn btn-secondary" onclick={resetWizard} disabled={applyingSwap}>
                Annuler
              </button>
              <button class="btn btn-primary btn-large" onclick={handleApplyRemap} disabled={applyingSwap}>
                {#if applyingSwap}
                  <span class="spinner-small"></span> Remappage en cours...
                {:else}
                  🔄 Appliquer la configuration & Importer
                {/if}
              </button>
            </div>
          </div>

        <!-- STEP 3: SUCCESS AND PATH REPORTING -->
        {:else if currentStep === 3}
          <div class="wizard-step success-step">
            <div class="success-header">
              <span class="success-badge">✓</span>
              <h3>Le traitement a été appliqué avec succès !</h3>
              <p>Les fichiers de sauvegarde ont été remappés et déployés conformément à votre configuration.</p>
            </div>
 
            <div class="summary-details" style="text-align: left; background: rgba(0,0,0,0.15); border: 1px solid var(--border-color); border-radius: 12px; padding: 1.5rem; display: flex; flex-direction: column; gap: 1rem; margin-bottom: 2rem;">
              {#if targetSaveMode === 'server_export'}
                <div class="summary-row" style="display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.9rem;">
                  <strong>Mode d'importation :</strong>
                  <span style="color: var(--text-muted);">Exportation pour Serveur Dédié (Multiplayer)</span>
                </div>
                <div class="summary-row" style="display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.9rem;">
                  <strong>Dossier du monde pour le serveur :</strong>
                  <span class="path-display" style="word-break: break-all; color: var(--text-code); font-family: monospace;">{finalPath}</span>
                </div>
              {:else}
                <div class="summary-row" style="display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.9rem;">
                  <strong>Mode d'importation :</strong>
                  <span style="color: var(--text-muted);">Sauvegarde locale coop ({targetSaveMode === 'overwrite' ? 'Écrasement' : 'Création'})</span>
                </div>
                <div class="summary-row" style="display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.9rem;">
                  <strong>Sauvegarde finale déployée :</strong>
                  <span class="path-display" style="word-break: break-all; color: var(--text-code); font-family: monospace;">{finalPath}</span>
                </div>
                {#if backupPath}
                  <div class="summary-row" style="display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.9rem;">
                    <strong>Sauvegarde de sécurité (Backup) créée :</strong>
                    <span class="path-display" style="word-break: break-all; color: var(--text-muted); font-size: 0.85rem;">{backupPath}</span>
                  </div>
                {/if}
              {/if}
              
              <div class="summary-row" style="display: flex; flex-direction: column; gap: 0.4rem; font-size: 0.9rem; border-top: 1px solid var(--border-color); padding-top: 1rem;">
                <strong>Modifications des profils joueurs effectuées :</strong>
                <ul style="margin: 0.3rem 0 0 1.2rem; padding: 0; font-size: 0.85rem; color: var(--text-muted); list-style-type: disc; display: flex; flex-direction: column; gap: 0.3rem;">
                  {#each mappings as row}
                    {#if row.action === 'remap'}
                      <li>Remappage : <strong>{row.source_name}</strong> ➔ <code>{getEffectiveTargetGuid(row).substring(0, 16)}...</code></li>
                    {:else if row.action === 'duplicate'}
                      <li>Clonage/Copie : <strong>{row.source_name}</strong> ➔ <code>{getEffectiveTargetGuid(row).substring(0, 16)}...</code></li>
                    {:else if row.action === 'delete'}
                      <li>Suppression : <strong>{row.source_name}</strong> (non importé)</li>
                    {:else}
                      <li>Préservé : <strong>{row.source_name}</strong> (GUID d'origine)</li>
                    {/if}
                  {/each}
                </ul>
              </div>
            </div>
 
            <div class="notice-info" style="background-color: rgba(37, 99, 235, 0.05); border-left: 4px solid var(--accent); padding: 1rem; border-radius: 0 8px 8px 0; text-align: left; font-size: 0.85rem; line-height: 1.5; margin-bottom: 2rem;">
              {#if targetSaveMode === 'server_export'}
                💡 <strong>Que faire maintenant ?</strong> Déposez simplement le dossier généré (portant le GUID du monde) dans le répertoire <code>SaveGames/0/</code> de votre serveur dédié Palworld. Les joueurs rejoignant le serveur avec leur compte Steam respectif retrouveront automatiquement leur personnage, inventaire et niveau !
              {:else}
                💡 <strong>Que faire maintenant ?</strong> Lancez simplement Palworld sur ce PC et chargez le monde correspondant. Les joueurs se connectant en coop locale récupéreront leur personnage et leur progression exactement là où ils s'étaient arrêtés.
              {/if}
            </div>
 
            <button class="btn btn-primary" onclick={resetWizard}>
              Faire un autre import
            </button>
          </div>
        {/if}
      </div>
    {/if}
  </main>
</div>

<style>
  :global(html), :global(body) {
    margin: 0;
    padding: 0;
    background-color: #0b0f19;
    width: 100%;
    height: 100%;
    overflow-x: hidden;
  }

  :root {
    --bg-main: #0b0f19;
    --bg-card: #151d30;
    --border-color: #24324f;
    --accent: #2563eb;
    --accent-hover: #3b82f6;
    --accent-glow: rgba(37, 99, 235, 0.4);
    --success: #10b981;
    --success-bg: rgba(16, 185, 129, 0.1);
    --error: #ef4444;
    --error-bg: rgba(239, 68, 68, 0.1);
    --text-main: #f1f5f9;
    --text-muted: #94a3b8;
    --text-code: #38bdf8;
    font-family: 'Outfit', 'Inter', sans-serif;
  }

  /* Base Layout */
  .app-layout {
    min-height: 100vh;
    background-color: var(--bg-main);
    color: var(--text-main);
    padding: 2rem;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    align-items: center;
  }

  /* Header Section */
  .header {
    text-align: center;
    margin-bottom: 2.5rem;
    width: 100%;
    max-width: 800px;
  }
  .logo-area {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 0.8rem;
  }
  .logo-icon-container {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 48px;
    height: 48px;
    z-index: 2;
  }
  .logo-svg {
    width: 32px;
    height: 32px;
    color: #38bdf8;
    z-index: 2;
  }
  .pulse-ring {
    position: absolute;
    width: 48px;
    height: 48px;
    background: var(--accent-glow);
    border-radius: 50%;
    z-index: 1;
    animation: pulse 2.5s infinite alternate;
  }
  .header h1 {
    font-size: 2.5rem;
    font-weight: 700;
    margin: 0;
    background: linear-gradient(135deg, #ffffff 0%, #38bdf8 100%);
    -webkit-background-clip: text;
    -webkit-text-fill-color: transparent;
  }
  .version-tag {
    display: inline-block;
    font-size: 0.75rem;
    background-color: var(--accent);
    color: #ffffff;
    -webkit-text-fill-color: #ffffff;
    padding: 0.2rem 0.6rem;
    border-radius: 9999px;
    margin-left: 0.5rem;
    vertical-align: middle;
    font-weight: 600;
    letter-spacing: normal;
    box-shadow: 0 0 10px var(--accent-glow);
  }
  .subtitle {
    font-size: 1rem;
    color: var(--text-muted);
    margin-top: 0.5rem;
  }

  /* Toast Notification */
  .toast {
    position: fixed;
    top: 20px;
    right: 20px;
    padding: 1rem 1.5rem;
    border-radius: 8px;
    display: flex;
    align-items: center;
    gap: 0.8rem;
    box-shadow: 0 10px 25px rgba(0,0,0,0.5);
    z-index: 1000;
    animation: slideIn 0.3s ease-out;
  }
  .toast.info { background-color: var(--bg-card); border: 1px solid var(--accent); color: var(--text-main); }
  .toast.success { background-color: #064e3b; border: 1px solid var(--success); color: #ecfdf5; }
  .toast.error { background-color: #7f1d1d; border: 1px solid var(--error); color: #fef2f2; }

  /* Navigation Tabs */
  .tabs-nav {
    display: flex;
    gap: 1rem;
    margin-bottom: 2rem;
    width: 100%;
    max-width: 800px;
  }
  .tabs-nav button {
    flex: 1;
    background-color: var(--bg-card);
    border: 1px solid var(--border-color);
    color: var(--text-muted);
    padding: 1rem;
    border-radius: 12px;
    font-size: 1rem;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.3s ease;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 0.6rem;
  }
  .tab-svg {
    width: 20px;
    height: 20px;
    color: inherit;
  }
  .tabs-nav button:hover {
    border-color: var(--accent-hover);
    color: var(--text-main);
  }
  .tabs-nav button.active {
    background: linear-gradient(135deg, var(--accent) 0%, #1d4ed8 100%);
    border-color: var(--accent-hover);
    color: #ffffff;
    box-shadow: 0 0 15px var(--accent-glow);
  }

  /* Content Cards */
  .main-content {
    width: 100%;
    max-width: 800px;
  }
  .content-card {
    background-color: var(--bg-card);
    border: 1px solid var(--border-color);
    border-radius: 16px;
    padding: 2rem;
    box-shadow: 0 15px 35px rgba(0,0,0,0.3);
  }
  .card-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 1.5rem;
  }
  .card-header h2 {
    font-size: 1.4rem;
    font-weight: 600;
    margin: 0;
  }
  .description {
    color: var(--text-muted);
    font-size: 0.95rem;
    line-height: 1.5;
    margin-bottom: 2rem;
  }

  /* Save List Export */
  .save-list {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }
  .save-item {
    background-color: rgba(255,255,255,0.02);
    border: 1px solid var(--border-color);
    border-radius: 12px;
    padding: 1.5rem;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1.5rem;
    transition: border-color 0.25s;
  }
  .save-item:hover {
    border-color: var(--accent-hover);
  }
  .save-details {
    flex: 1;
  }
  .world-title {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    margin-bottom: 0.8rem;
  }
  .world-svg {
    width: 20px;
    height: 20px;
    color: #38bdf8;
    flex-shrink: 0;
  }
  .world-icon {
    font-size: 1.2rem;
  }
  .world-title h3 {
    margin: 0;
    font-size: 1.15rem;
    font-weight: 600;
    color: #ffffff;
  }
  .meta-grid {
    display: grid;
    grid-template-columns: 1fr;
    gap: 0.4rem;
    font-size: 0.85rem;
    color: var(--text-muted);
  }
  .meta-grid code {
    color: var(--text-code);
  }

  /* Wizard Stepper */
  .wizard-stepper {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 2.5rem;
    border-bottom: 1px solid var(--border-color);
    padding-bottom: 1.5rem;
  }
  .step-indicator {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    opacity: 0.4;
    transition: opacity 0.3s;
  }
  .step-indicator.active {
    opacity: 1;
  }
  .step-indicator.completed {
    opacity: 0.8;
  }
  .step-indicator.completed .step-num {
    background-color: var(--success);
    color: #ffffff;
  }
  .step-num {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    background-color: #334155;
    color: #ffffff;
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 600;
    font-size: 0.85rem;
  }
  .step-indicator.active .step-num {
    background-color: var(--accent);
  }
  .step-label {
    font-size: 0.9rem;
    font-weight: 500;
  }
  .step-line {
    flex: 1;
    height: 2px;
    background-color: #334155;
    margin: 0 1rem;
  }
  .step-line.filled {
    background-color: var(--accent);
  }

  /* File Drop Zone */
  .drop-zone {
    border: 2px dashed var(--border-color);
    border-radius: 12px;
    padding: 3.5rem;
    text-align: center;
    cursor: pointer;
    background-color: rgba(255,255,255,0.01);
    transition: all 0.3s ease;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.8rem;
  }
  .drop-zone:hover {
    border-color: var(--accent-hover);
    background-color: rgba(37, 99, 235, 0.05);
  }
  .drop-svg {
    width: 48px;
    height: 48px;
    color: var(--text-muted);
    margin-bottom: 0.5rem;
    display: inline-block;
  }
  .drop-title {
    font-size: 1.1rem;
    font-weight: 500;
    color: var(--text-main);
  }
  .drop-subtitle {
    font-size: 0.85rem;
    color: var(--text-muted);
  }

  /* Wizard Form Configuration */
  .swap-form {
    display: flex;
    flex-direction: column;
    gap: 1.5rem;
    margin-top: 1rem;
  }
  .form-group {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }
  .form-group label {
    font-size: 0.95rem;
    font-weight: 500;
    color: #cbd5e1;
  }
  .label-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .toggle-mode {
    display: flex;
    border: 1px solid var(--border-color);
    border-radius: 6px;
    overflow: hidden;
  }
  .toggle-mode button {
    background: transparent;
    border: none;
    color: var(--text-muted);
    padding: 0.3rem 0.6rem;
    font-size: 0.75rem;
    font-weight: 500;
    cursor: pointer;
  }
  .toggle-mode button.active {
    background-color: var(--accent);
    color: #ffffff;
  }
  .select-wrapper {
    position: relative;
  }
  .select-wrapper::after {
    content: "▼";
    font-size: 0.7rem;
    color: var(--text-muted);
    position: absolute;
    right: 15px;
    top: 50%;
    transform: translateY(-50%);
    pointer-events: none;
  }
  select, input[type="text"] {
    width: 100%;
    background-color: #0b0f19;
    border: 1px solid var(--border-color);
    padding: 0.8rem 1rem;
    border-radius: 8px;
    color: #ffffff;
    font-size: 0.95rem;
    box-sizing: border-box;
    outline: none;
    transition: border-color 0.25s;
  }
  select {
    appearance: none;
  }
  select:focus, input[type="text"]:focus {
    border-color: var(--accent-hover);
  }
  .input-help {
    font-size: 0.8rem;
    color: var(--text-muted);
    line-height: 1.4;
  }
  .separator {
    border: 0;
    border-top: 1px solid var(--border-color);
    margin: 1rem 0;
  }

  /* Radio Group */
  .radio-group {
    display: flex;
    gap: 1.5rem;
    margin: 0.3rem 0;
  }
  .radio-label {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.9rem;
    cursor: pointer;
  }
  .radio-label input {
    cursor: pointer;
  }

  /* Manual Destination Form */
  .manual-destination {
    display: grid;
    grid-template-columns: 1fr 1.5fr;
    gap: 1rem;
    margin-top: 0.5rem;
  }
  .input-pair {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }
  .input-pair label {
    font-size: 0.8rem;
    color: var(--text-muted);
  }
  .with-action {
    display: flex;
    gap: 0.5rem;
  }

  /* Success View */
  .success-step {
    text-align: center;
  }
  .success-badge {
    display: inline-flex;
    width: 60px;
    height: 60px;
    border-radius: 50%;
    background-color: var(--success-bg);
    border: 2px solid var(--success);
    color: var(--success);
    align-items: center;
    justify-content: center;
    font-size: 2.2rem;
    margin-bottom: 1.5rem;
    font-weight: bold;
    box-shadow: 0 0 20px rgba(16, 185, 129, 0.2);
  }
  .success-header h3 {
    font-size: 1.5rem;
    margin: 0 0 0.5rem 0;
  }
  .success-header p {
    color: var(--text-muted);
    margin: 0 0 2rem 0;
  }
  .summary-details {
    background-color: rgba(0,0,0,0.15);
    border: 1px solid var(--border-color);
    border-radius: 12px;
    padding: 1.5rem;
    text-align: left;
    margin-bottom: 1.5rem;
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }
  .summary-row {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    font-size: 0.9rem;
    border-bottom: 1px solid rgba(255,255,255,0.03);
    padding-bottom: 0.8rem;
  }
  .summary-row:last-child {
    border: none;
    padding: 0;
  }
  .summary-row code {
    color: var(--text-code);
  }
  .path-display {
    word-break: break-all;
  }
  .notice-info {
    background-color: rgba(37, 99, 235, 0.05);
    border-left: 4px solid var(--accent);
    padding: 1rem;
    border-radius: 0 8px 8px 0;
    text-align: left;
    font-size: 0.85rem;
    line-height: 1.5;
    margin-bottom: 2rem;
  }

  /* Error and Warnings */
  .error-banner {
    background-color: var(--error-bg);
    border: 1px solid var(--error);
    border-radius: 8px;
    padding: 1rem;
    margin-top: 1rem;
    text-align: left;
  }
  .error-banner h4 {
    margin: 0 0 0.5rem 0;
    color: #fca5a5;
  }
  .error-banner pre {
    margin: 0;
    font-size: 0.8rem;
    color: var(--text-main);
    white-space: pre-wrap;
    word-break: break-all;
  }
  .warning-text {
    color: #f59e0b;
    font-size: 0.85rem;
    margin: 0;
  }

  /* Buttons */
  .btn {
    border-radius: 8px;
    padding: 0.75rem 1.25rem;
    font-size: 0.9rem;
    font-weight: 600;
    cursor: pointer;
    border: 1px solid transparent;
    transition: all 0.2s ease;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 0.5rem;
  }
  .btn-primary {
    background: linear-gradient(135deg, var(--accent) 0%, #1d4ed8 100%);
    color: #ffffff;
  }
  .btn-primary:hover {
    background: linear-gradient(135deg, var(--accent-hover) 0%, var(--accent) 100%);
    box-shadow: 0 0 12px var(--accent-glow);
  }
  .btn-secondary {
    background-color: #334155;
    border-color: #475569;
    color: #f1f5f9;
  }
  .btn-secondary:hover {
    background-color: #475569;
  }
  .btn-large {
    padding: 0.9rem 2rem;
    font-size: 1rem;
  }
  .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .action-buttons {
    display: flex;
    justify-content: flex-end;
    gap: 1rem;
    margin-top: 2rem;
  }

  /* Spinners and Loaders */
  .loader-container {
    padding: 3rem 1rem;
    text-align: center;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1rem;
  }
  .spinner {
    width: 40px;
    height: 40px;
    border: 4px solid rgba(255,255,255,0.05);
    border-top: 4px solid var(--accent);
    border-radius: 50%;
    animation: spin 1s linear infinite;
  }
  .spinner-small {
    width: 16px;
    height: 16px;
    border: 2px solid rgba(255,255,255,0.2);
    border-top: 2px solid #ffffff;
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
    display: inline-block;
  }
  .empty-state {
    padding: 4rem 2rem;
    text-align: center;
    display: flex;
    flex-direction: column;
    align-items: center;
  }
  .empty-svg {
    width: 56px;
    height: 56px;
    color: var(--text-muted);
    margin-bottom: 1.2rem;
    display: inline-block;
  }
  .empty-state p {
    margin: 0.3rem 0;
  }
  .hint {
    font-size: 0.85rem;
    color: var(--text-muted);
  }
  .small-sub {
    font-size: 0.75rem;
  }

  /* Animations */
  @keyframes spin {
    0% { transform: rotate(0deg); }
    100% { transform: rotate(360deg); }
  }
  @keyframes pulse {
    0% { transform: scale(0.9); opacity: 0.3; }
    100% { transform: scale(1.1); opacity: 0.7; }
  }
  @keyframes slideIn {
    0% { transform: translateY(-20px); opacity: 0; }
    100% { transform: translateY(0); opacity: 1; }
  }
</style>

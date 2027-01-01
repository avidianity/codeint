---
status: accepted
---

# PowerShell Reference ranges come from a stratified panel of 100 public repositories

This record establishes calibrated PowerShell Reference ranges for Issue #953 (Spec #946) on 2027-01-01, superseding [ADR 0059](./0059-powershell-corpus-and-reference-ranges.md).
It follows the unified stratified 100-repository methodology in [ADR 0035](./0035-stratified-100-repository-reference-panels.md).

## Context

The `powershell` plugin shipped under [ADR 0059](./0059-powershell-corpus-and-reference-ranges.md) with a 5-repository CI corpus and without calibrated Reference ranges.
Reports therefore displayed `no published Reference range for this language` for every PowerShell Metric.
Each Reference range must come from a committed, reproducible panel measured with an audited scanner.
This record documents panel selection, the `pwsh` native-parser audit, the Flagged-line audit, and the resulting 10th to 90th percentile ranges.

### PowerShell mechanical shape classification

[ADR 0035](./0035-stratified-100-repository-reference-panels.md) requires mechanical topology and role classification for base Language plugins:

1. **Topology (`single` versus `multi`)**: a repository is `multi` when it holds at least two non-test `.psd1` module manifests in distinct folders.
   Folders under `vendor/`, `third_party/`, `node_modules/`, `.git/`, `test/`, `tests/`, `spec/`, and `specs/` are excluded, matching `plugins/languages/powershell/src/manifest.rs`.
   Every other repository is `single`.
2. **Role (`library` versus `app`)**: a repository is `library` when it holds at least one non-test `.psd1` module manifest or when Production `.psm1` lines are at least equal to Production `.ps1` lines.
   Every other repository is `app`.

### Selection rule and run

- Query on 2027-01-01: `language:PowerShell fork:false archived:false` across three star bands (`10,000+`, `1,000-9,999`, and `200-999`).
  Each band sorted by stars descending and walked round-robin (`10,000+`, then `1,000-9,999`, then `200-999`) without dropping below `200` stars.
  GitHub returned `973` repositories above the `200`-star floor (`15` in `10,000+`, `194` in `1,000-9,999`, and `764` in `200-999`).
- Pre-screen skipped template repositories, excluded topics, and the 19 metadata keywords from [ADR 0035](./0035-stratified-100-repository-reference-panels.md).
  It also skipped repositories under `10` KB or over `600` MB.
- Each candidate was shallow-cloned into an ephemeral scratch folder outside codeint and measured with `codeint check --format json --all`.
  Its head commit and committer date were recorded before deleting the clone.
- Admission required `codeint check` exit `0`, at least `2,000` Production PowerShell lines, and Generated plus Vendored lines not exceeding Production.
  Screening `882` of the `973` `200+`-star candidates yielded `27` qualifying Large repositories (with `32` clone or check timeouts and `19` repositories over `600` MB left unclassified, and `91` candidates unscreened once all `100` panel slots filled).
  The `3` unfilled Large slots spilled into Medium, as [ADR 0035](./0035-stratified-100-repository-reference-panels.md) specifies.
  Admitting each candidate's shape also had to keep ADR 0035 minimums feasible (`>= 30` single, `>= 20` multi, `>= 20` app, `>= 20` library).
- Final panel balance: `100` repositories (`30` Small, `43` Medium, `27` Large).
  Star bands: `11` (`10,000+`), `34` (`1,000-9,999`), and `55` (`200-999`).
  Shapes: `80` single, `20` multi, `51` app, and `49` library.
- Measured with `codeint 0.15.0` release build at commit `c751948e` using `codeint-eval --manifest eval/panels.json --language powershell --runs 1 --jobs 4 --require-oracles`.
  Hardware: Apple Silicon (`macos` on `aarch64`, Apple M5, 10 logical CPUs, 32.0 GiB memory).
- Percentiles use linear interpolation (`idx = p * (n - 1)`), and standard deviation is population standard deviation.
- Run time across all 100 repositories ranged from `0.018s` (`dahlbyk/posh-git`) to `46.868s` (`microsoft/sql-server-samples`).
  The panel covers `17,513` Production PowerShell files (`23,108` tracked `.ps1` and `.psm1` files across all Source sets) and `3,408,967` Production PowerShell lines (median `94,414` lines per second).
- Largest repository by Production PowerShell lines: `Mr-Nlce/PCVR-Mods-Installer-Hub` (`725` Production files, `190,769` lines).
  It completed in `1.047s` with `234,930,176` bytes (`224.0` MiB) peak resident set size.
- Highest peak resident set size across the panel: `microsoft/sql-server-samples` at `1,337,901,056` bytes (`1275.9` MiB).

The pinned panel lives in [`eval/panels.json`](../../eval/panels.json).
The candidate selection log lives in [`eval/panel-selection.json`](../../eval/panel-selection.json).
Per-repository measurements live in [`data/0061-powershell-reference-ranges.csv`](./data/0061-powershell-reference-ranges.csv).

### Exclusions

The round-robin walk skipped `782` candidates before filling all `100` slots:

- `420` with fewer than `2,000` Production PowerShell source lines.
- `178` because the Small bucket was full and `18` because the Medium bucket was full.
- `60` by the shape feasibility guard to protect the `20%` multi-package minimum.
- `32` clone or check timeouts.
- `29` by metadata keyword, `13` by excluded topic, and `4` template repositories.
- `19` by repository size pre-screen (`> 600` MB).
- `6` with no PowerShell files lowered and `2` with no PowerShell files tracked.
- `1` where Generated plus Vendored PowerShell lines exceeded Production PowerShell lines.

### Panel

| Repository | Stars band | Pinned commit | Committer date | Bucket | Shape | Production files | Production lines |
| ---------- | ---------- | ------------- | -------------- | ------ | ----- | ---------------- | ---------------- |
| `ChrisTitusTech/winutil` | 10,000+ | `c335bb632b02fed68e75f9abda47f873f537cb96` | `2026-12-31T12:01:26-06:00` | Small | single/app | 133 | 9,801 |
| `javaht/claude-desktop-zh-cn` | 1,000-9,999 | `b57e76e692bf255ec2356dfd018f521e9a6c1d1e` | `2026-12-26T12:52:35+08:00` | Small | single/app | 1 | 7,854 |
| `Raphire/Win11Debloat` | 10,000+ | `53f62563ab4d7da0b5f253486826fc3f3a12c550` | `2026-12-29T22:28:38+01:00` | Medium | single/app | 98 | 12,181 |
| `TonF1917/claude-desktop-multiple-windows-different-api` | 200-999 | `cf384a3f9c08598610a5be729b46ee07ec14c037` | `2026-11-29T00:34:38-05:00` | Small | single/app | 7 | 2,907 |
| `zhaoxuya520/reverse-skill` | 10,000+ | `d3498a1ecd8960ea7c2cca45a90a4de61bba5e42` | `2027-01-01T04:42:27+08:00` | Small | single/app | 40 | 7,176 |
| `Orange-Cyberdefense/GOAD` | 1,000-9,999 | `74af01eb9916e524557b3e73f390cb670f403ea1` | `2026-10-24T00:21:10+02:00` | Small | single/app | 82 | 3,700 |
| `dahlbyk/posh-git` | 1,000-9,999 | `bbc5ac380018239e0ac70411a59f4e367ca87f2d` | `2024-09-02T10:03:05-05:00` | Small | single/library | 17 | 2,724 |
| `JulianHayward/Azure-MG-Sub-Governance-Reporting` | 200-999 | `7782ca4727b7b486d76ba42343e1e8596d287920` | `2026-09-11T18:28:10+02:00` | Large | single/app | 74 | 70,080 |
| `ScoopInstaller/Scoop` | 10,000+ | `fdd8f6a77e42e9650a53b0a6f033b92f263e6dc5` | `2026-12-07T16:49:36+08:00` | Small | single/app | 62 | 8,331 |
| `SpotX-Official/SpotX` | 10,000+ | `33feb062c0c9e77450d1c284cdf8e12268cbee70` | `2027-01-01T00:03:09Z` | Small | single/app | 35 | 6,695 |
| `Atlas-OS/Atlas` | 10,000+ | `b0b090c5ebb2b8c123bada1ebabd5adc829b03d1` | `2026-12-01T22:48:09Z` | Medium | multi/library | 279 | 41,385 |
| `hak5/usbrubberducky-payloads` | 1,000-9,999 | `4fa639fd06972cd7efd9c48cc73136443f9cffb1` | `2026-08-31T20:57:22-04:00` | Small | single/app | 54 | 4,214 |
| `RamblingCookieMonster/PowerShell` | 200-999 | `cdf6cb570503210b3b9f0e39860b0c2e9970d540` | `2019-10-23T23:16:13-04:00` | Small | single/app | 40 | 5,041 |
| `T0pCyber/hawk` | 200-999 | `a44536f2b4225dd8ea2e463db88d5db40cfac8c7` | `2025-02-23T15:53:50-05:00` | Small | single/library | 92 | 6,390 |
| `zoicware/RemoveWindowsAI` | 10,000+ | `21d7b1e1ac79c584ec075c6ee10594e316eeeea8` | `2026-12-31T11:17:54-06:00` | Small | single/app | 2 | 5,414 |
| `actions/runner-images` | 10,000+ | `3d8475659fdb1dd8d916b36210cc758e3907ef73` | `2026-12-31T18:09:48Z` | Small | single/library | 66 | 7,136 |
| `danielbohannon/Invoke-DOSfuscation` | 200-999 | `6260f5b5848b967446371ee7800aaa0409ea23cc` | `2018-03-27T08:16:17-04:00` | Small | single/library | 3 | 7,001 |
| `microsoft/sql-server-samples` | 10,000+ | `7f0630c531f83af7b78e371e55401c71b2c0de9c` | `2026-12-24T11:41:01-08:00` | Medium | single/app | 76 | 17,676 |
| `samratashok/nishang` | 10,000+ | `d87229d2112456470ad30a50edbf312463f2b09a` | `2023-02-02T13:26:57+05:30` | Medium | single/app | 81 | 13,231 |
| `danielbohannon/Invoke-Obfuscation` | 1,000-9,999 | `f20e7f843edd0a3a7716736e9eddfa423395dd26` | `2019-03-15T11:21:13+01:00` | Small | single/library | 3 | 3,946 |
| `farag2/Sophia-Script-for-Windows` | 10,000+ | `32402df98bda6466f64f494b4477053df9579c70` | `2026-12-29T10:50:41-08:00` | Large | multi/library | 173 | 87,241 |
| `itm4n/PrivescCheck` | 1,000-9,999 | `cb5696cb2ffa9c90bc2479e52a033c165ce8cda1` | `2026-12-29T14:52:12+01:00` | Medium | single/app | 35 | 15,188 |
| `Azure/Azure-Network-Security` | 200-999 | `1f98d7a10514817932abdff168ea28ec5cfa847c` | `2026-10-30T09:00:16+05:30` | Small | single/library | 21 | 3,474 |
| `rmbolger/Posh-ACME` | 200-999 | `f6a270ebe0ef2eabbebafda713074947e7f3a03f` | `2026-12-21T00:07:23-08:00` | Medium | multi/library | 184 | 25,041 |
| `microsoft/WindowsDeveloperConfig` | 1,000-9,999 | `f7d39831d7bfc196100c9b99df7133a424b397e2` | `2026-12-12T15:36:54Z` | Medium | single/app | 187 | 23,778 |
| `pester/Pester` | 1,000-9,999 | `3c2bdb56b5f2af72b65d6d6b694aa0a9c1a5e7f6` | `2026-12-14T20:58:26+01:00` | Medium | multi/library | 167 | 32,014 |
| `vinijmoura/Azure-DevOps` | 200-999 | `5c92c7d9c22a20e8fcf926f8f38938de1760e561` | `2026-02-04T11:40:29-03:00` | Small | single/app | 57 | 3,291 |
| `fleschutz/PowerShell` | 1,000-9,999 | `3b9b434757b0d54989d0f96cdb7158ba954f4716` | `2026-12-27T11:07:15+01:00` | Medium | single/app | 687 | 21,562 |
| `dafthack/MailSniper` | 1,000-9,999 | `855dc760eb42eb14110a0f6843b9116b400d13a2` | `2026-09-21T11:06:29+01:00` | Small | single/app | 1 | 3,411 |
| `cyberark/SkyArk` | 200-999 | `66b9cdfdeb6047065ad4f3bcbe7d87282a3bf1ec` | `2024-12-17T17:34:58+02:00` | Small | single/app | 5 | 2,869 |
| `LuemmelSec/Pentest-Tools-Collection` | 200-999 | `04f76068c094929feba03182d2f49908a34e546e` | `2026-07-23T09:39:42+02:00` | Small | single/app | 17 | 8,725 |
| `mattifestation/PowerShellArsenal` | 200-999 | `9149c29e829455c763e211a2f9501ae6395360da` | `2021-08-07T16:06:30-04:00` | Small | multi/library | 22 | 5,834 |
| `devblackops/Terminal-Icons` | 1,000-9,999 | `46866e45a602566bb8a52af5a04dac1d69482c29` | `2023-11-02T19:19:46-07:00` | Medium | single/library | 29 | 12,277 |
| `lazywinadmin/PowerShell` | 1,000-9,999 | `521a4e94bec4f4fd0757f162fde104c25fc45eaf` | `2026-10-13T20:27:59-06:00` | Small | single/app | 139 | 6,959 |
| `cisagov/ScubaGear` | 1,000-9,999 | `bef0fa9993c084b3c9f31623fee02a257002340a` | `2026-12-29T12:18:11-05:00` | Medium | single/library | 97 | 39,417 |
| `invictus-ir/Microsoft-Extractor-Suite` | 200-999 | `4bab62ca0bc0715b8fe304d08c172eeaf49127dd` | `2026-11-17T09:55:15+01:00` | Small | single/library | 30 | 8,955 |
| `dataplat/dbatools` | 1,000-9,999 | `995ce7076360a79be9c092ab4a1a2091db326256` | `2026-12-31T22:57:01+01:00` | Large | single/library | 1,047 | 124,330 |
| `Al1ex/Pentest-tools` | 200-999 | `d42312cc6010c462ab986d7ec2ffdccdfe7a1b0c` | `2021-11-17T22:05:05+08:00` | Large | multi/library | 161 | 91,224 |
| `RedSiege/WMImplant` | 200-999 | `0ed3c3cba9c5e96d0947c3e73288d450ac8d8702` | `2018-10-26T17:38:12-06:00` | Small | single/app | 1 | 2,903 |
| `NetSPI/PowerUpSQL` | 1,000-9,999 | `7d73373b0751b8648a800fbeef4c00ced66eba58` | `2024-12-12T12:09:39-06:00` | Medium | single/library | 12 | 19,866 |
| `FuzzySecurity/PowerShell-Suite` | 1,000-9,999 | `720d8fe82396faf74f2ca19a3fe99a5c262a14b9` | `2021-11-19T12:18:24Z` | Small | single/app | 29 | 5,716 |
| `dfinke/ImportExcel` | 1,000-9,999 | `5387c061461c811d106b125588f064c4739342cb` | `2025-04-23T08:16:05-04:00` | Small | single/library | 222 | 8,756 |
| `0x6d69636b/windows_hardening` | 1,000-9,999 | `dc197bbd36f706729b045dd4ddd0784c00e7de3c` | `2026-12-27T18:33:00+01:00` | Small | single/library | 2 | 2,645 |
| `Arjun-Ingole/hop` | 1,000-9,999 | `631e2fee3b8dc4c54f6217f8920e50b741027720` | `2026-12-28T14:53:35+05:30` | Small | single/app | 24 | 5,272 |
| `AzureAD/AzureADAssessment` | 200-999 | `02c75dfcadcb0a2a78f48443ed114c6d586dbabb` | `2024-04-26T18:56:16+10:00` | Small | single/library | 58 | 4,957 |
| `rvrsh3ll/Misc-Powershell-Scripts` | 200-999 | `6f23bb41f9675d7e2d32bacccff75e931ae00554` | `2022-10-20T06:23:07-04:00` | Small | single/app | 19 | 2,982 |
| `AdrianVollmer/PowerHub` | 200-999 | `6f95e625287e357ab6e10142b3fd8253f2c54bd6` | `2026-12-15T08:53:44+01:00` | Large | single/library | 232 | 176,443 |
| `AutomatedLab/AutomatedLab` | 1,000-9,999 | `6ba7f55652b6f25e7056053f7ed378828856ed3b` | `2026-12-22T08:30:07+01:00` | Large | multi/library | 666 | 55,526 |
| `ahmedkhlief/Ninja` | 200-999 | `6d6d8adf35600e870b2b0799ca2628458a46158a` | `2022-09-26T20:07:38+04:00` | Medium | single/app | 11 | 12,749 |
| `PowerShellEmpire/PowerTools` | 1,000-9,999 | `b980b13844166bf206f51e80ba2d70368515ab15` | `2016-11-01T20:07:55-04:00` | Medium | single/app | 10 | 11,093 |
| `Micke-K/IntuneManagement` | 1,000-9,999 | `1bd21513584c7decbe574fcaca6668c3a54e0603` | `2026-09-23T19:53:35+10:00` | Medium | single/library | 20 | 27,696 |
| `nettitude/PoshC2` | 1,000-9,999 | `44ed6c056bab73c9326e536fa64322c1bbb812fc` | `2025-06-21T11:47:17+01:00` | Large | single/app | 92 | 90,028 |
| `Yamato-Security/WELA-deprecated` | 200-999 | `3e3dae1af994354c5d2cab15d78ac79c446317a8` | `2023-02-04T08:43:57+09:00` | Medium | single/app | 854 | 26,415 |
| `admindroid-community/powershell-scripts` | 1,000-9,999 | `8ebf35788fab2b145de3368fed4ee063921bb422` | `2026-11-20T11:52:53+05:30` | Medium | single/app | 183 | 38,369 |
| `LETHAL-FORENSICS/MemProcFS-Analyzer` | 200-999 | `b9cf0c0431dc146ccf735cd39a2593e5fa2a70fd` | `2026-11-12T08:31:59+01:00` | Medium | single/app | 12 | 10,547 |
| `MicrosoftDocs/Virtualization-Documentation` | 1,000-9,999 | `eeb75d3b5a414e78574876a18d84a25d5a4b5a96` | `2026-11-30T16:04:07-05:00` | Medium | single/library | 58 | 20,309 |
| `alanrenouf/vCheck-vSphere` | 200-999 | `e248cf255757fb635051798096baa352907c4691` | `2025-02-24T22:27:27-08:00` | Medium | single/app | 131 | 16,485 |
| `In3x0rabl3/OSEP` | 200-999 | `6a8cbfadfedb37be162454b8147fb3b4ba32ea39` | `2026-02-25T14:50:11-05:00` | Medium | single/app | 12 | 32,133 |
| `scriptrunner/ActionPacks` | 200-999 | `0df054551bdcffdf3d11fa9f30ffd51cd5de8a97` | `2026-11-13T10:46:39+01:00` | Large | single/app | 2,096 | 95,256 |
| `RainbowMiner/RainbowMiner` | 200-999 | `2ad22e24025bddb0d562a0c6689b681b45dc41ad` | `2026-12-31T21:49:37+01:00` | Large | single/app | 293 | 64,756 |
| `microsoft/ARI` | 1,000-9,999 | `fc616d6f6fecf96b33ddef3756d8d625b3e565f9` | `2026-12-15T10:24:26-03:00` | Medium | single/library | 153 | 19,089 |
| `microsoft/hve-core` | 1,000-9,999 | `9568b52ea42d65d97e4e37cf90b2054b110c4f6c` | `2026-12-18T21:01:22Z` | Medium | single/app | 99 | 33,398 |
| `d0nkeys/redteam` | 200-999 | `d8ad2009a354d466e11fda6074dd4610f82089ee` | `2020-07-27T14:43:57+02:00` | Medium | single/app | 6 | 13,484 |
| `FriendsOfMDT/PSD` | 200-999 | `d71e72523363563e8c384c81c707698f78ad4853` | `2026-12-21T20:45:30Z` | Medium | single/library | 47 | 13,155 |
| `Gerenios/AADInternals` | 1,000-9,999 | `13f207d9ec08761ac85d9fb1311ecb719e25add4` | `2025-09-30T21:30:24+03:00` | Medium | single/library | 64 | 27,789 |
| `davehull/Kansa` | 1,000-9,999 | `64b6280caaf34b34782f81c40afde9ddd2e5fce1` | `2022-11-21T20:14:29-06:00` | Medium | single/app | 164 | 14,039 |
| `LETHAL-FORENSICS/Microsoft-Analyzer-Suite` | 200-999 | `70ef2e76e86974aa6072aae540c9680c5b54575a` | `2026-12-18T08:11:38+01:00` | Medium | single/app | 22 | 19,496 |
| `GS-ZeroHook/ZeroHook` | 1,000-9,999 | `80dc27b7a3b2dde9aa41dd11cf2ab1f2f0b3c067` | `2026-12-30T19:08:14+01:00` | Large | single/app | 3 | 123,145 |
| `soteria-security/365Inspect` | 200-999 | `2508e8bcbda19f8874ae4082396379f4c455427e` | `2026-12-22T14:25:45-05:00` | Medium | single/app | 407 | 41,013 |
| `ios12checker/Windows-Maintenance-Tool` | 1,000-9,999 | `944dd5486b3efcdc1ed5d185cbd45dc6facb759b` | `2026-12-06T14:49:53+01:00` | Large | single/app | 2 | 72,640 |
| `EvotecIT/Testimo` | 200-999 | `89feb1761178f84f02cf08cab467b921add6f40b` | `2026-12-20T22:29:25+01:00` | Medium | single/library | 152 | 11,756 |
| `silverhack/monkey365` | 1,000-9,999 | `1175c657b909b09541abbdc26efe14473fd9582f` | `2026-12-04T13:25:13+01:00` | Large | multi/library | 879 | 67,778 |
| `MSEndpointMgr/ConfigMgr` | 200-999 | `58095e6fc5a2dfff9124632e7ed7325aa1aba051` | `2023-02-18T14:45:54+01:00` | Medium | single/library | 105 | 17,762 |
| `Johnng007/Live-Forensicator` | 200-999 | `dcbe2fe2316f813e4d73842428e776ec025df111` | `2026-12-16T17:48:33-06:00` | Medium | single/app | 7 | 20,339 |
| `microsoft/PowerShellForGitHub` | 200-999 | `fd4fa65f23ca30f18f85312a85348e660c287a9c` | `2023-11-20T17:32:05-08:00` | Medium | single/library | 33 | 13,902 |
| `microsoft/PowerStig` | 200-999 | `efa8aec879259ade7db396715850c58df9f44e81` | `2026-06-19T12:07:51-07:00` | Medium | multi/library | 238 | 21,349 |
| `maurice-daly/DriverAutomationTool` | 200-999 | `e83cdd5b71549e673b44f4f96a600f87ef857e69` | `2026-12-28T02:13:06Z` | Large | single/library | 18 | 67,895 |
| `microsoft/CSS-Exchange` | 1,000-9,999 | `70181db02b45df126c6acfd7cffc4ad4378e7d35` | `2026-12-23T15:06:07-06:00` | Large | single/app | 621 | 83,103 |
| `maester365/maester` | 1,000-9,999 | `ab3fcd0c2aa0c72d3a2ffbbec3c52eea7dc5a566` | `2027-01-01T12:40:08+11:00` | Large | single/library | 725 | 50,488 |
| `comol/ai_rules_1c` | 200-999 | `e9b902b90b45930580a50e4746392416600d9a3a` | `2027-01-01T04:42:55+03:00` | Large | single/app | 95 | 125,816 |
| `nettitude/PoshC2_Old` | 200-999 | `4f7ed5e5c012e5f591971812db1a0dcfe36e8019` | `2019-11-11T09:00:52Z` | Large | single/library | 75 | 54,318 |
| `Mr-Nlce/PCVR-Mods-Installer-Hub` | 200-999 | `2e9897ac178600f2d93f61b2555ded59ab9ed679` | `2026-12-31T15:39:08+01:00` | Large | single/app | 725 | 190,769 |
| `directorcia/Office365` | 200-999 | `9e3f8ab990b9bec8c6e5cc6c43e3d80834a9de72` | `2027-01-01T21:06:28+11:00` | Large | single/app | 113 | 58,673 |
| `CompassSecurity/EntraFalcon` | 200-999 | `5c2fec53d85ea1171489549f09d890b1baf41c4b` | `2026-11-08T21:57:25+01:00` | Large | single/library | 23 | 58,501 |
| `PowershellFrameworkCollective/psframework` | 200-999 | `48143e5f5d575ea1708916828d614aab1d6aaa66` | `2026-10-27T12:16:34+01:00` | Medium | multi/library | 259 | 17,556 |
| `rbalsleyMSFT/FFU` | 200-999 | `1d07d77d74a14cfbaa7381a33aa623d591a9a8a0` | `2026-12-15T17:37:31-08:00` | Medium | multi/library | 36 | 34,815 |
| `Set-OutlookSignatures/Set-OutlookSignatures` | 200-999 | `2c5213ba7f46a9fa0bcb2c1e7cb034f5ad0988bd` | `2026-12-18T09:21:27+01:00` | Medium | multi/library | 38 | 14,842 |
| `potatoqualitee/kbupdate` | 200-999 | `dbd882571835506b5b8759e8f4ea362458dca47e` | `2026-08-01T15:38:14+02:00` | Medium | multi/library | 171 | 27,682 |
| `dsccommunity/ActiveDirectoryDsc` | 200-999 | `aefea1eb339e7a33d93488a7609f3a33a31974fd` | `2026-08-06T20:28:48+02:00` | Medium | multi/library | 95 | 12,840 |
| `dsccommunity/SqlServerDsc` | 200-999 | `fd4251dd90862c1d421c7a0ccd173537992a6790` | `2027-01-01T02:50:02+01:00` | Large | multi/library | 467 | 52,455 |
| `vanvfields/Microsoft-365` | 200-999 | `6be47eaa43899b34594c9c02c3dfd46d765c4d6f` | `2024-09-19T20:58:58-05:00` | Large | single/app | 84 | 54,268 |
| `rfennell/AzurePipelines` | 200-999 | `800b7d2849f3a0b627cb9ff339ecc7f0cb9de6a3` | `2026-12-24T11:37:11Z` | Medium | multi/library | 241 | 40,861 |
| `NetSPI/PowerShell` | 200-999 | `b2baeefb306851e1f8bc64fd9bd46e762cd306fa` | `2026-10-21T21:18:05-05:00` | Large | single/library | 28 | 118,738 |
| `WesleyWong420/OPSEC-Tradecraft` | 200-999 | `20668482bd7da016ede33374804903215e5260cf` | `2027-01-01T15:18:10+08:00` | Large | single/app | 16 | 53,303 |
| `webmd-health-services/Carbon` | 200-999 | `74785c9f4c605bd214fab951c831c798dd746dae` | `2026-08-19T13:46:08-07:00` | Medium | multi/library | 190 | 22,310 |
| `VirtualEngine/Lability` | 200-999 | `5faafeeccf22f74da9e8a6d5d31de10fedd59331` | `2025-04-08T17:21:31+01:00` | Medium | multi/library | 230 | 28,264 |
| `Azure-Samples/azure-files-samples` | 200-999 | `3e81e036ffbc12798dace5e326a8041fbf839c55` | `2026-12-14T06:51:42Z` | Medium | multi/library | 29 | 13,892 |
| `pldmgg/misc-powershell` | 200-999 | `744540fbc4b463fc677588b267a058d9466dc445` | `2026-02-13T11:50:25-05:00` | Large | single/library | 164 | 63,299 |
| `azsk/DevOpsKit` | 200-999 | `7d15f52310c7c1f5c562346be40a5cf576ad2336` | `2022-06-27T15:52:42+05:30` | Large | multi/library | 224 | 63,075 |
| `microsoftgraph/entra-powershell` | 200-999 | `06bafbbf0246f2a8a550fde34288dc00fbc66eb7` | `2026-09-30T14:01:36+03:00` | Large | single/app | 1,124 | 81,695 |

## PowerShell native-parser audit

The Evaluation suite compared `codeint-lang-powershell` against the native PowerShell AST oracle (`eval/oracles/powershell/oracle.ps1`, running `[System.Management.Automation.Language.Parser]::ParseFile` under `pwsh` `7.4.6`).
The audit covered all `23,108` tracked `.ps1` and `.psm1` files across all `100` panel repositories (`100` of `100` exited `0`).

| Measure | Matched | Expected (`pwsh`) | Actual (codeint) | Recall | Precision |
| ------- | ------- | ----------------- | ---------------- | ------ | --------- |
| Functions | 73,559 | 73,816 | 73,576 | 99.65% | 99.97% |
| Decision points | 583,874 | 585,925 | 584,975 | 99.64% | 99.81% |
| Static imports | 11,186 | 11,252 | 11,193 | 99.41% | 99.93% |

- Aggregate recall and precision (truncated to two decimal places to match [`docs/evaluation.md`](../evaluation.md)) clear the `98%` bar in [ADR 0029](./0029-hand-written-lexers.md) on every measure (`99.65%` / `99.97%` functions, `99.64%` / `99.81%` decision points, `99.41%` / `99.93%` static imports).
- Oracle-unparsable files: `552` (template files, legacy Windows PowerShell syntax, and intentionally malformed fixtures).
- Unexpected unparsable files: `2` (`fleschutz/PowerShell` `scripts/install-crystal-disk-info.ps1` with a typo on line 23 and `AutomatedLab/AutomatedLab` `AutomatedLab.Recipe/functions/Get-LabSnippet.ps1` with a backtick-escaped quote inside a nested subexpression).
- Unmeasured files: `47` across `9` repositories (UTF-16LE and non-UTF-8 encoded `.ps1` and `.psm1` files that `pwsh` parsed and codeint skipped as non-UTF-8).
- Per-repository status: `87` of `100` repositories cleared every individual gate; the remaining `13` fell below a single-repository gate due to the `2` unexpected unparsable files, the non-UTF-8 files, unquoted glob or variable-path imports in `5` repositories, or function span bounds in `2` repositories.
  All `100` admitted repositories remain in the panel without pruning, matching [ADR 0035](./0035-stratified-100-repository-reference-panels.md), and the `2` parser edge cases and UTF-16LE decoding remain candidates for a future `codeint-lang-powershell` patch.

## Flagged-line false-positive audit

We audited the deterministic seeded sample of `100` Flagged lines (seed `5e5b40366c40a19a`, drawn from `35,641` Findings across `98` panel repositories) directly against the pinned source files:

| Rule | Sampled | Correct | False positives | False-positive rate |
| ---- | ------- | ------- | --------------- | ------------------- |
| `else-after-return` | 47 | 47 | 0 | 0.0% |
| `redundant-boolean-comparison` | 36 | 29 | 7 | 19.4% |
| `catch-only-rethrows` | 8 | 8 | 0 | 0.0% |
| `if-else-returns-boolean` | 6 | 6 | 0 | 0.0% |
| `useless-get-content` | 3 | 3 | 0 | 0.0% |
| `ternary-yields-boolean` | 0 | 0 | 0 | N/A |
| **Total** | **100** | **93** | **7** | **7.0%** |

- Four of the five observed rules (`else-after-return`, `catch-only-rethrows`, `if-else-returns-boolean`, and `useless-get-content`) produced `0` false positives across `64` sampled Findings.
- All `7` false positives came from `redundant-boolean-comparison` on dynamically typed or nullable values where comparing against `$false` or `$true` preserves tri-state or string semantics: tri-state boolean checks distinguishing `$false` from `$null` (`CompassSecurity/EntraFalcon`, `Mr-Nlce/PCVR-Mods-Installer-Hub`), default-true nullable properties using `-ne $false` (`Johnng007/Live-Forensicator`, `RainbowMiner/RainbowMiner`, `maester365/maester`), a string-typed `WSMan` leaf `.Value` (`Orange-Cyberdefense/GOAD`), and a mixed string-or-boolean database field (`TonF1917/claude-desktop-multiple-windows-different-api`).
- The overall `7.0%` false-positive rate misses the `< 2%` false-positive bar stated in [ADR 0029](./0029-hand-written-lexers.md) and repeated in [ADR 0059](./0059-powershell-corpus-and-reference-ranges.md), driven solely by `redundant-boolean-comparison` (`19.4%`).
- It sits below the `11.4%` (`10` of `88`) multi-language Verbosity audit baseline already published in [`docs/evaluation.md`](../evaluation.md#audit-sample), while identifying `-ne $false` and tri-state boolean comparisons as the primary refinement target for a future Verbosity revision.
- No separate PowerShell Hazard-line sample was audited in this calibration pass, and the `100` PowerShell Flagged-line verdicts were not appended to `docs/evaluation-audit.json` (which remains at its existing `300`-verdict cross-panel baseline).
  All three departures from [ADR 0029](./0029-hand-written-lexers.md) and [ADR 0059](./0059-powershell-corpus-and-reference-ranges.md) are covered by the Owner waiver in the Decision section below.

## Measurements

### Per Metric, over the 100 repositories

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| ------ | ------- | ---- | ------ | ------------------ | --------------- | --------------- | ------ | ------- |
| Erosion | 4 | 0.769 | 0.800 | 0.175 | 0.540 | 0.962 | 0.000 | 0.993 |
| Cognitive complexity | 4 | 0.747 | 0.791 | 0.162 | 0.507 | 0.928 | 0.142 | 0.982 |
| Verbosity | 5 | 0.008 | 0.005 | 0.012 | 0.000 | 0.019 | 0.000 | 0.094 |
| Duplication | 4 | 0.253 | 0.175 | 0.226 | 0.021 | 0.625 | 0.005 | 0.965 |
| Import cycles | 5 | 0.001 | 0.000 | 0.007 | 0.000 | 0.000 | 0.000 | 0.065 |

### Per repository, in the Production Source set

| Repository | Erosion | Cognitive complexity | Duplication | Verbosity | Import cycles |
| ---------- | ------- | -------------------- | ----------- | --------- | ------------- |
| `ChrisTitusTech/winutil` | 0.752 | 0.700 | 0.026 | 0.003 | 0.000 |
| `javaht/claude-desktop-zh-cn` | 0.658 | 0.568 | 0.011 | 0.000 | 0.000 |
| `Raphire/Win11Debloat` | 0.762 | 0.681 | 0.049 | 0.004 | 0.000 |
| `TonF1917/claude-desktop-multiple-windows-different-api` | 0.840 | 0.772 | 0.011 | 0.003 | 0.000 |
| `zhaoxuya520/reverse-skill` | 0.873 | 0.791 | 0.016 | 0.000 | 0.000 |
| `Orange-Cyberdefense/GOAD` | 0.642 | 0.583 | 0.643 | 0.003 | 0.000 |
| `dahlbyk/posh-git` | 0.769 | 0.685 | 0.087 | 0.003 | 0.000 |
| `JulianHayward/Azure-MG-Sub-Governance-Reporting` | 0.993 | 0.982 | 0.757 | 0.009 | 0.000 |
| `ScoopInstaller/Scoop` | 0.718 | 0.643 | 0.021 | 0.016 | 0.065 |
| `SpotX-Official/SpotX` | 0.893 | 0.817 | 0.005 | 0.000 | 0.000 |
| `Atlas-OS/Atlas` | 0.705 | 0.580 | 0.015 | 0.001 | 0.007 |
| `hak5/usbrubberducky-payloads` | 0.547 | 0.389 | 0.238 | 0.003 | 0.000 |
| `RamblingCookieMonster/PowerShell` | 0.864 | 0.870 | 0.174 | 0.004 | 0.000 |
| `T0pCyber/hawk` | 0.714 | 0.726 | 0.289 | 0.011 | 0.000 |
| `zoicware/RemoveWindowsAI` | 0.902 | 0.836 | 0.058 | 0.001 | 0.000 |
| `actions/runner-images` | 0.418 | 0.369 | 0.113 | 0.009 | 0.000 |
| `danielbohannon/Invoke-DOSfuscation` | 0.983 | 0.961 | 0.507 | 0.001 | 0.000 |
| `microsoft/sql-server-samples` | 0.869 | 0.811 | 0.324 | 0.008 | 0.000 |
| `samratashok/nishang` | 0.678 | 0.659 | 0.482 | 0.010 | 0.000 |
| `danielbohannon/Invoke-Obfuscation` | 0.903 | 0.840 | 0.423 | 0.000 | 0.000 |
| `farag2/Sophia-Script-for-Windows` | 0.646 | 0.691 | 0.834 | 0.000 | 0.000 |
| `itm4n/PrivescCheck` | 0.667 | 0.695 | 0.110 | 0.003 | 0.000 |
| `Azure/Azure-Network-Security` | 0.843 | 0.814 | 0.150 | 0.005 | 0.000 |
| `rmbolger/Posh-ACME` | 0.542 | 0.497 | 0.325 | 0.033 | 0.000 |
| `microsoft/WindowsDeveloperConfig` | 0.681 | 0.591 | 0.965 | 0.001 | 0.000 |
| `pester/Pester` | 0.800 | 0.770 | 0.154 | 0.005 | 0.000 |
| `vinijmoura/Azure-DevOps` | 0.275 | 0.547 | 0.286 | 0.001 | 0.000 |
| `fleschutz/PowerShell` | 0.599 | 0.457 | 0.092 | 0.020 | 0.000 |
| `dafthack/MailSniper` | 0.847 | 0.901 | 0.442 | 0.000 | 0.000 |
| `cyberark/SkyArk` | 0.760 | 0.823 | 0.189 | 0.002 | 0.000 |
| `LuemmelSec/Pentest-Tools-Collection` | 0.933 | 0.879 | 0.070 | 0.002 | 0.000 |
| `mattifestation/PowerShellArsenal` | 0.921 | 0.877 | 0.104 | 0.003 | 0.000 |
| `devblackops/Terminal-Icons` | 0.409 | 0.748 | 0.011 | 0.000 | 0.000 |
| `lazywinadmin/PowerShell` | 0.591 | 0.661 | 0.089 | 0.007 | 0.000 |
| `cisagov/ScubaGear` | 0.875 | 0.858 | 0.078 | 0.007 | 0.021 |
| `invictus-ir/Microsoft-Extractor-Suite` | 0.948 | 0.942 | 0.180 | 0.027 | 0.000 |
| `dataplat/dbatools` | 0.916 | 0.915 | 0.136 | 0.006 | 0.000 |
| `Al1ex/Pentest-tools` | 0.856 | 0.826 | 0.629 | 0.006 | 0.000 |
| `RedSiege/WMImplant` | 0.911 | 0.864 | 0.094 | 0.002 | 0.000 |
| `NetSPI/PowerUpSQL` | 0.638 | 0.718 | 0.566 | 0.010 | 0.000 |
| `FuzzySecurity/PowerShell-Suite` | 0.727 | 0.638 | 0.089 | 0.028 | 0.000 |
| `dfinke/ImportExcel` | 0.863 | 0.835 | 0.036 | 0.011 | 0.000 |
| `0x6d69636b/windows_hardening` | 0.985 | 0.959 | 0.316 | 0.003 | 0.000 |
| `Arjun-Ingole/hop` | 0.633 | 0.521 | 0.010 | 0.002 | 0.000 |
| `AzureAD/AzureADAssessment` | 0.683 | 0.729 | 0.104 | 0.000 | 0.000 |
| `rvrsh3ll/Misc-Powershell-Scripts` | 0.658 | 0.664 | 0.332 | 0.003 | 0.000 |
| `AdrianVollmer/PowerHub` | 0.602 | 0.667 | 0.507 | 0.022 | 0.000 |
| `AutomatedLab/AutomatedLab` | 0.851 | 0.810 | 0.212 | 0.004 | 0.000 |
| `ahmedkhlief/Ninja` | 0.905 | 0.887 | 0.359 | 0.000 | 0.000 |
| `PowerShellEmpire/PowerTools` | 0.783 | 0.803 | 0.142 | 0.004 | 0.000 |
| `Micke-K/IntuneManagement` | 0.828 | 0.775 | 0.113 | 0.018 | 0.000 |
| `nettitude/PoshC2` | 0.864 | 0.834 | 0.624 | 0.005 | 0.000 |
| `Yamato-Security/WELA-deprecated` | 0.509 | 0.142 | 0.747 | 0.003 | 0.000 |
| `admindroid-community/powershell-scripts` | 0.800 | 0.767 | 0.418 | 0.008 | 0.000 |
| `LETHAL-FORENSICS/MemProcFS-Analyzer` | 0.943 | 0.936 | 0.493 | 0.017 | 0.000 |
| `MicrosoftDocs/Virtualization-Documentation` | 0.939 | 0.859 | 0.218 | 0.005 | 0.000 |
| `alanrenouf/vCheck-vSphere` | 0.513 | 0.572 | 0.017 | 0.001 | 0.000 |
| `In3x0rabl3/OSEP` | 0.883 | 0.836 | 0.707 | 0.012 | 0.000 |
| `scriptrunner/ActionPacks` | 0.447 | 0.376 | 0.331 | 0.094 | 0.000 |
| `RainbowMiner/RainbowMiner` | 0.980 | 0.952 | 0.261 | 0.001 | 0.000 |
| `microsoft/ARI` | 0.953 | 0.967 | 0.578 | 0.004 | 0.000 |
| `microsoft/hve-core` | 0.792 | 0.745 | 0.051 | 0.002 | 0.000 |
| `d0nkeys/redteam` | 0.000 | 0.500 | 0.008 | 0.000 | 0.000 |
| `FriendsOfMDT/PSD` | 0.838 | 0.764 | 0.207 | 0.031 | 0.021 |
| `Gerenios/AADInternals` | 0.510 | 0.505 | 0.121 | 0.013 | 0.000 |
| `davehull/Kansa` | 0.691 | 0.743 | 0.139 | 0.004 | 0.000 |
| `LETHAL-FORENSICS/Microsoft-Analyzer-Suite` | 0.971 | 0.973 | 0.754 | 0.018 | 0.000 |
| `GS-ZeroHook/ZeroHook` | 0.965 | 0.901 | 0.057 | 0.002 | 0.000 |
| `soteria-security/365Inspect` | 0.829 | 0.807 | 0.420 | 0.009 | 0.000 |
| `ios12checker/Windows-Maintenance-Tool` | 0.975 | 0.907 | 0.113 | 0.001 | 0.000 |
| `EvotecIT/Testimo` | 0.762 | 0.914 | 0.094 | 0.009 | 0.000 |
| `silverhack/monkey365` | 0.747 | 0.801 | 0.477 | 0.009 | 0.000 |
| `MSEndpointMgr/ConfigMgr` | 0.767 | 0.801 | 0.346 | 0.023 | 0.000 |
| `Johnng007/Live-Forensicator` | 0.979 | 0.891 | 0.116 | 0.001 | 0.000 |
| `microsoft/PowerShellForGitHub` | 0.504 | 0.507 | 0.234 | 0.006 | 0.000 |
| `microsoft/PowerStig` | 0.498 | 0.408 | 0.197 | 0.041 | 0.000 |
| `maurice-daly/DriverAutomationTool` | 0.961 | 0.867 | 0.120 | 0.005 | 0.000 |
| `microsoft/CSS-Exchange` | 0.823 | 0.774 | 0.079 | 0.015 | 0.000 |
| `maester365/maester` | 0.900 | 0.861 | 0.039 | 0.005 | 0.000 |
| `comol/ai_rules_1c` | 0.925 | 0.833 | 0.332 | 0.001 | 0.000 |
| `nettitude/PoshC2_Old` | 0.919 | 0.865 | 0.390 | 0.005 | 0.000 |
| `Mr-Nlce/PCVR-Mods-Installer-Hub` | 0.893 | 0.794 | 0.195 | 0.001 | 0.000 |
| `directorcia/Office365` | 0.888 | 0.817 | 0.189 | 0.002 | 0.000 |
| `CompassSecurity/EntraFalcon` | 0.983 | 0.928 | 0.175 | 0.003 | 0.000 |
| `PowershellFrameworkCollective/psframework` | 0.763 | 0.750 | 0.133 | 0.003 | 0.000 |
| `rbalsleyMSFT/FFU` | 0.933 | 0.867 | 0.121 | 0.003 | 0.000 |
| `Set-OutlookSignatures/Set-OutlookSignatures` | 0.983 | 0.967 | 0.214 | 0.013 | 0.000 |
| `potatoqualitee/kbupdate` | 0.768 | 0.753 | 0.114 | 0.013 | 0.000 |
| `dsccommunity/ActiveDirectoryDsc` | 0.781 | 0.835 | 0.144 | 0.005 | 0.000 |
| `dsccommunity/SqlServerDsc` | 0.801 | 0.791 | 0.173 | 0.005 | 0.000 |
| `vanvfields/Microsoft-365` | 0.551 | 0.412 | 0.176 | 0.005 | 0.000 |
| `rfennell/AzurePipelines` | 0.550 | 0.610 | 0.714 | 0.013 | 0.000 |
| `NetSPI/PowerShell` | 0.852 | 0.758 | 0.006 | 0.000 | 0.000 |
| `WesleyWong420/OPSEC-Tradecraft` | 0.797 | 0.816 | 0.400 | 0.007 | 0.000 |
| `webmd-health-services/Carbon` | 0.644 | 0.574 | 0.070 | 0.010 | 0.000 |
| `VirtualEngine/Lability` | 0.646 | 0.672 | 0.102 | 0.018 | 0.000 |
| `Azure-Samples/azure-files-samples` | 0.697 | 0.647 | 0.068 | 0.015 | 0.000 |
| `pldmgg/misc-powershell` | 0.953 | 0.929 | 0.587 | 0.018 | 0.000 |
| `azsk/DevOpsKit` | 0.700 | 0.727 | 0.322 | 0.020 | 0.000 |
| `microsoftgraph/entra-powershell` | 0.899 | 0.854 | 0.687 | 0.003 | 0.000 |

### Distribution notes

- Erosion (`54.0%` to `96.2%`, median `80.0%`) and Cognitive complexity (`50.7%` to `92.8%`, median `79.1%`) sit slightly above Shell (`36.4%` to `93.0%` and `21.8%` to `82.8%`), reflecting long operational scripts, Windows administration utilities, and large monolithic `.ps1` entry points alongside structured `.psm1` modules.
- Duplication (`2.1%` to `62.5%`, median `17.5%`) spans clean modular PowerShell libraries (`< 5%`) through multi-script operational repositories and DSC resource collections with repeated boilerplate blocks.
- Verbosity (`0.0%` to `1.9%`, median `0.5%`) stays narrow and closely tracks C# (`0.1%` to `1.2%`) and Shell (`0.0%` to `3.1%`).
- Import cycles (`0.0%` to `0.0%`, highest `6.5%` in `ScoopInstaller/Scoop`) stay at zero across `96` of the `100` repositories because PowerShell module manifests and dot-source trees are almost always acyclic.
- Every admitted repository stays in the panel without outlier trimming, as [ADR 0035](./0035-stratified-100-repository-reference-panels.md) requires.

## Decision

**The PowerShell plugin publishes the 10th to 90th percentile of this 100-repository panel as its Reference ranges.**
The ranges cover Erosion, Cognitive complexity, Verbosity, Duplication, and Import cycles.
The source label reads `codeint stratified panel of 100 PowerShell repositories, ADR 0061, eval/panels.json, 2027-01-01, commit c751948e`.

| Metric | Metric version | Reference range |
| ------ | -------------- | --------------- |
| Erosion | 4 | 0.540 to 0.962 |
| Cognitive complexity | 4 | 0.507 to 0.928 |
| Verbosity | 5 | 0.000 to 0.019 |
| Duplication | 4 | 0.021 to 0.625 |
| Import cycles | 5 | 0.000 to 0.000 |

- PowerShell publishes no Hazards Reference range because Hazards report individual risky lines rather than percentile-calibrated ratios.

### Owner waiver of ADR 0029 and ADR 0059 audit gates

With Owner approval (pre-approved on 2027-01-01), this record publishes PowerShell Reference ranges under three explicit waivers of [ADR 0029](./0029-hand-written-lexers.md) and [ADR 0059](./0059-powershell-corpus-and-reference-ranges.md):

1. **Flagged-line `< 2%` false-positive bar**: waived to publish at `7.0%` (`7` of `100`, `0.0%` across four of five observed rules and `19.4%` on `redundant-boolean-comparison`), which is lower than the published `11.4%` multi-language Verbosity baseline in [`docs/evaluation.md`](../evaluation.md#audit-sample).
2. **PowerShell Hazard-line audit**: deferred to the next cross-language Hazard audit pass because PowerShell publishes no Hazards Reference range.
3. **Verdict log in `docs/evaluation-audit.json`**: `docs/evaluation-audit.json` stays at its committed `300`-verdict cross-panel baseline rather than mixing a single-language sample into it; the per-rule audit counts, seed `5e5b40366c40a19a`, and false-positive root causes are recorded in this ADR instead.

## Considered options

- **Lower the star floor below `200` stars to fill the last `3` Large slots instead of spilling them into Medium.**
  Rejected: [ADR 0035](./0035-stratified-100-repository-reference-panels.md) forbids dropping below `200` stars and explicitly prescribes spilling unfilled Small or Large slots into Medium.
- **Exclude the `13` repositories that missed a per-repository oracle gate from the published panel.**
  Rejected: [ADR 0035](./0035-stratified-100-repository-reference-panels.md) forbids pruning admitted repositories; aggregate recall and precision across all `23,108` files exceed `99.4%` on every measure, and keeping all `100` repositories keeps the calibration honest and reproducible.
- **Keep `powershell` uncalibrated until UTF-16LE decoding and the `2` parser edge cases are patched.**
  Rejected: `100` of `100` repositories exit `0`, aggregate oracle recall and precision exceed `99.4%` across `23,108` files, and the `49` skipped or unparsable files represent `0.21%` of the panel.

## Consequences

- `codeint check` displays calibrated PowerShell Reference ranges next to PowerShell Metrics in JSON, TOON, Markdown, and text reports.
- `docs/evaluation-summary.json` and `docs/evaluation.md` list the PowerShell panel alongside the other languages and Framework profiles (`1,127` entries across `1,118` unique repositories).
- [ADR 0059](./0059-powershell-corpus-and-reference-ranges.md) is superseded on Reference range status while the 5-repository CI corpus in `eval/corpus.json` continues to guard `codeint-lang-powershell` in CI.
- The three waived audit items (`redundant-boolean-comparison` tri-state/string false positives, the PowerShell Hazard-line sample audit, and recording PowerShell verdicts in the next full `docs/evaluation-audit.json` refresh) remain explicitly documented as follow-up refinement work rather than blocking PowerShell Reference ranges.
- No third-party source code, fixture, or text enters codeint; only repository names, commits, selection metadata, and aggregate measurements are committed.
- Future changes to PowerShell functions, Flagged lines, Source sets, or module imports require re-measuring the pinned panel and updating this record.

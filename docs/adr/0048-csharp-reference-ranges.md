---
status: accepted
---

# C# Reference ranges come from a stratified panel of 100 public repositories

This record establishes calibrated C# Reference ranges for Ticket #800 (Spec #790) on 2026-12-10 using the unified stratified 100-repository methodology of [ADR 0035](./0035-stratified-100-repository-reference-panels.md).

## Context

The `csharp` Language plugin shipped under [ADR 0047](./0047-csharp-lexer-namespaces-and-nuget.md) without calibrated Reference ranges, so reports displayed `no published Reference range for this language` for every C# Metric.
A Reference range must come from a committed, reproducible panel of real public repositories measured with an audited scanner.
This record documents the stratified 100-repository C# panel selection, the Roslyn native-parser audit across all 100 repositories, one lexer fix made during calibration, and the resulting 10th to 90th percentile Reference ranges.

### C# mechanical shape classification

[ADR 0035](./0035-stratified-100-repository-reference-panels.md) requires mechanical topology and role classification for base Language plugins:

1. **Topology (`single` versus `multi`)**: a repository is `multi` when it holds at least two non-test `.csproj` projects in distinct folders outside `bin/`, `obj/`, `vendor/`, `third_party/`, and `node_modules/`, and `single` otherwise.
2. **Role (`app` versus `library`)**: a repository is `app` when any non-test `.csproj` declares `<OutputType>` as `Exe`, `WinExe`, or `AppContainerExe`, uses an application SDK (`Microsoft.NET.Sdk.Web`, `Microsoft.NET.Sdk.Worker`, `Microsoft.NET.Sdk.Razor`, `Microsoft.NET.Sdk.BlazorWebAssembly`, or `Microsoft.NET.Sdk.WindowsDesktop`), sets `<UseWPF>`, `<UseWindowsForms>`, or `<UseMaui>` to `true`, or ships a sibling `Program.cs` file.
   Every other repository is `library`.

### Selection rule and run

- Query on 2026-12-10: `language:C# fork:false archived:false` across three GitHub star bands (`10,000+`, `1,000-9,999`, and `200-999`), sorted strictly by stars descending within each band and walked round-robin (`10,000+`, then `1,000-9,999`, then `200-999`).
- Pre-screen: skip template repositories, repositories with excluded topics or the 19 deterministic metadata keywords from [ADR 0035](./0035-stratified-100-repository-reference-panels.md), repositories under `10` KB, and repositories over `600` MB.
- Shallow-clone each candidate into an ephemeral scratch folder outside codeint, record the head commit and committer date, run `codeint check --format json --all`, and delete the clone immediately.
- Admit a candidate when `codeint check` exits `0`, Production C# source lines are at least `2,000`, Generated plus Vendored C# source lines do not exceed Production, its size bucket is still open (`30` Small, `40` Medium, `30` Large), and admitting its `(topology, role)` leaves all ADR 0035 shape minimums feasible (`>= 30` single, `>= 20` multi, `>= 20` app, `>= 20` library).
- Final panel balance: `100` repositories (`30` Small, `40` Medium, `30` Large); star bands `30` (`10,000+`), `34` (`1,000-9,999`), and `36` (`200-999`); topology `30` single and `70` multi; roles `80` app and `20` library.
- Active Framework profiles across the panel: `25` repositories activated `aspnet-core` and `7` repositories activated `ef-core`.
- Measured with a `codeint 0.10.7` release build at commit `667a53b6b3d9` using `codeint-eval --runs 1 --require-oracles` on Apple Silicon (`macos` on `aarch64`, 10 logical CPUs, 32.0 GiB memory).
- Every percentile interpolates linearly between the two nearest ranked values (`idx = p * (n - 1)`), and standard deviation is the population standard deviation, matching `codeint-eval`.
- Run time across the 100 panel repositories: `0.008s` to `48.897s` (`dotnet/aspnetcore`), totaling `74.50s` across `64,014` Production C# files and `6,353,816` Production C# source lines (median throughput `445,364` Production lines per second).
- Largest panel repository by Production C# lines: `PowerShell/PowerShell` (`1,155` Production C# files, `452,692` Production C# source lines), which completed in `0.410s` with `292,192,256` bytes peak resident set size.
- Highest peak resident set size across the panel: `dotnet/aspnetcore` at `1,546,698,752` bytes (`1,475.0` MiB).

The full pinned panel lives in [`eval/panels.json`](../../eval/panels.json), the complete candidate selection log lives in [`eval/panel-selection.json`](../../eval/panel-selection.json), and the per-repository calibration measurements live in [`data/0048-csharp-reference-ranges.csv`](./data/0048-csharp-reference-ranges.csv).

### Exclusions

The round-robin walk skipped `339` candidates before filling all `100` slots:

- `85` because the Medium bucket was full and `72` because the Large bucket was full.
- `55` by the shape feasibility guard to protect the `30%` single-package and `20%` library minimums.
- `38` with fewer than `2,000` Production C# source lines.
- `28` by metadata keyword, `4` by excluded topic, and `3` template repositories.
- `27` by repository size pre-screen (`< 10` KB or `> 600` MB).
- `21` clone or check timeouts.
- `6` where Generated plus Vendored C# lines exceeded Production C# lines.

### Panel

| Repository | Stars band | Pinned commit | Committer date | Bucket | Shape | Production files | Production lines |
| ---------- | ---------- | ------------- | -------------- | ------ | ----- | ---------------- | ---------------- |
| `2dust/v2rayN` | 10,000+ | `931f5efebd99b43469f5ce0f26a45a6c6eefff7a` | `2026-12-09T15:24:36+08:00` | Large | multi/app | 344 | 52,352 |
| `Unity-Technologies/HLODSystem` | 200-999 | `04be7e86357c5f3e11726b6ac9c33bd4fe1c3040` | `2023-02-15T20:08:34+09:00` | Medium | single/library | 93 | 11,751 |
| `jellyfin/jellyfin` | 10,000+ | `8cee3f045c1e67744674b7b650be0aab0a410012` | `2026-12-09T17:45:06+01:00` | Large | multi/app | 1,899 | 160,247 |
| `AutoDarkMode/Windows-Auto-Night-Mode` | 1,000-9,999 | `d1d8e24c5866291da9ff28327bb903a832451642` | `2026-12-02T21:58:11+01:00` | Medium | multi/app | 186 | 20,234 |
| `shadowsocks/shadowsocks-windows` | 10,000+ | `891d971682eefcaa2e640258d3b352a3ad3b2233` | `2025-01-01T16:08:23+08:00` | Medium | single/app | 78 | 11,184 |
| `MahApps/MahApps.Metro` | 1,000-9,999 | `9466e8acd96591e1f552841bc5357f376552bb57` | `2026-11-02T08:58:15+01:00` | Large | multi/app | 522 | 53,020 |
| `PowerShell/PowerShell` | 10,000+ | `fbf6e0988d656cd3086ba78755c281526654aaec` | `2026-12-08T12:10:09-08:00` | Large | multi/app | 1,155 | 452,692 |
| `restsharp/RestSharp` | 1,000-9,999 | `6da3160c6a201af4ae4189ef865ca063cb66aa68` | `2026-11-26T11:46:46+01:00` | Small | multi/app | 135 | 5,084 |
| `files-community/Files` | 10,000+ | `b36fcbd50f8f9e55823ed16a3362825f1c29f835` | `2026-12-09T10:36:00-05:00` | Large | multi/app | 1,213 | 112,925 |
| `lepoco/wpfui` | 1,000-9,999 | `35eae0e6975625ac3ff4b3426e89dcae66c8da06` | `2026-11-17T08:07:59+01:00` | Medium | multi/app | 525 | 45,121 |
| `ShareX/ShareX` | 10,000+ | `9a806cad31da045b8d474f406a2ddc20280a86df` | `2026-11-30T03:33:47+03:00` | Large | multi/app | 1,469 | 213,462 |
| `FluentValidation/FluentValidation` | 1,000-9,999 | `5903fa65863ec66dabf10646b9c09b33130a03e8` | `2026-11-13T13:02:34Z` | Small | multi/app | 151 | 6,733 |
| `huiyadanli/RevokeMsgPatcher` | 10,000+ | `b34c243a46b5445d65538ca64e3f754e0918438b` | `2026-11-17T14:18:04+08:00` | Small | multi/app | 44 | 3,593 |
| `bchavez/Bogus` | 1,000-9,999 | `6ece18c5c22648ab4606e45a0aaf2f07fc5259e4` | `2025-12-22T15:34:21-07:00` | Small | multi/app | 94 | 7,652 |
| `dotnet/aspnetcore` | 10,000+ | `a9f154a72dfa1e08d184d620fb2930bbe5cdae42` | `2026-12-09T15:23:29+01:00` | Large | multi/app | 6,633 | 435,465 |
| `Perfare/Il2CppDumper` | 1,000-9,999 | `4741d46ba9cd6159c5d853eb9d6fc48b4bfa2b1a` | `2024-07-06T22:47:22+08:00` | Small | single/app | 49 | 9,209 |
| `EasyHttp/EasyHttp` | 200-999 | `dab39a59e113c1fb35a73c47b6c426b05f70ebf0` | `2017-02-24T11:30:41-06:00` | Small | single/library | 44 | 2,140 |
| `dotnet/yarp` | 1,000-9,999 | `ce1321f907765e2b7ea768b806d5192b06b9d1da` | `2026-12-08T21:18:40Z` | Medium | multi/app | 429 | 20,942 |
| `linvi/tweetinvi` | 200-999 | `c2dd628e998698d3555301df4b15e9f68f9f73e8` | `2021-11-14T20:57:27Z` | Medium | multi/app | 995 | 41,735 |
| `iOfficeAI/OfficeCLI` | 10,000+ | `95b66e3392a33ec6150cbb2a18b2efaa99cabf76` | `2026-12-08T16:24:06+08:00` | Large | single/app | 371 | 193,804 |
| `felixse/FluentTerminal` | 1,000-9,999 | `4917b5f2a5faf6793142bf138e527fb08f09fccd` | `2026-12-06T19:25:17+01:00` | Medium | multi/app | 301 | 23,581 |
| `k1tbyte/Wand-Enhancer` | 10,000+ | `e8aecad4f9ea26c3820dfebda6371c6fef0f3035` | `2026-11-20T21:30:03+02:00` | Small | multi/app | 61 | 6,247 |
| `LibreHardwareMonitor/LibreHardwareMonitor` | 1,000-9,999 | `1c8a1456d1c8f3d28b81e81abe458ff76c351a30` | `2026-12-09T13:30:37+01:00` | Large | multi/app | 343 | 51,387 |
| `DevToys-app/DevToys` | 10,000+ | `2dbbc8aa594978d11165a0e8112243c96a277dbc` | `2026-09-28T17:45:50-07:00` | Medium | multi/app | 531 | 27,868 |
| `reactiveui/refit` | 1,000-9,999 | `3cd68cddec3338789c447891da653f87c2f0f6e0` | `2026-12-09T11:42:09+11:00` | Medium | multi/app | 810 | 44,262 |
| `inthehand/32feet` | 200-999 | `7c742b2397dc357e59504c231f908813072e5ca2` | `2026-12-03T12:47:46Z` | Large | multi/app | 868 | 80,795 |
| `AvaloniaUI/Avalonia` | 10,000+ | `7deedaadc759a21a9954323e658c649803a4a746` | `2026-12-09T18:19:50Z` | Large | multi/app | 3,447 | 330,198 |
| `gibbed/SteamAchievementManager` | 1,000-9,999 | `de8b71048a0cee3c3e97cd8535e0f55ca86513e4` | `2026-03-19T04:31:29-05:00` | Small | multi/app | 57 | 3,516 |
| `ClassicDIY/ModbusTool` | 200-999 | `eede3f3a26d781395ab1857a988fabb54ef572ac` | `2024-10-02T10:30:30-04:00` | Small | multi/app | 49 | 3,833 |
| `microsoft/calculator` | 10,000+ | `e6b8a4e94b5a3e8c29d82372366b72fbf4bfdb5c` | `2026-12-03T11:48:51-08:00` | Medium | multi/app | 127 | 20,953 |
| `git-ecosystem/git-credential-manager` | 1,000-9,999 | `ccf360b6c02fce732d063f6086ddf8c7b0830866` | `2026-12-03T14:03:29Z` | Medium | multi/app | 305 | 26,256 |
| `microsoft/semantic-kernel` | 10,000+ | `954afe44d3588ff3da2b82e649fcf7eb6f991dea` | `2026-12-08T14:28:50Z` | Large | multi/app | 1,477 | 94,497 |
| `litedb-org/LiteDB` | 1,000-9,999 | `b3c4406231908c6ca29f6d4b2769aa08351d6fc2` | `2026-10-26T21:40:26+01:00` | Large | multi/app | 781 | 72,582 |
| `reactiveui/splat` | 200-999 | `b87b8aedb0874e2a37a2a3ec6ecbc63d4c2226eb` | `2026-12-09T14:00:17+11:00` | Medium | multi/app | 237 | 18,262 |
| `BeyondDimension/SteamTools` | 10,000+ | `b082fbd3b7388c14f86366e03929e64e29280796` | `2026-12-09T19:53:02+08:00` | Large | multi/app | 1,019 | 81,939 |
| `SignalR/SignalR` | 1,000-9,999 | `37b5a2db9682316040dc5de9d69d8ec7307c571e` | `2026-10-07T12:54:36-07:00` | Medium | multi/app | 448 | 29,142 |
| `andydbc/HologramShader` | 200-999 | `45177a182edbbf761116d427ece02feb969ca1d6` | `2019-02-12T11:48:51-05:00` | Small | single/library | 83 | 8,402 |
| `NickeManarin/ScreenToGif` | 10,000+ | `a4d0a67c2131cd048ceec86cd40afc2f1a06f2fd` | `2026-07-28T11:15:05-03:00` | Large | multi/app | 644 | 61,444 |
| `HenJigg/wpf-abp` | 200-999 | `fa83dae95acbf5999be867ab07e55dbfecdc7c0a` | `2025-02-07T13:54:13+08:00` | Medium | multi/app | 1,224 | 45,190 |
| `RayWangQvQ/BiliBiliToolPro` | 1,000-9,999 | `b7fa477e547f82fd29ef5671da6ec74ffec3df65` | `2026-11-15T17:25:28+08:00` | Medium | multi/app | 427 | 20,784 |
| `Unity-Technologies/UnityPlayground` | 200-999 | `1784663d1790de7015b3adaa29e57c3276a8f19d` | `2026-11-03T12:13:43+01:00` | Medium | single/library | 360 | 20,329 |
| `icsharpcode/ILSpy` | 10,000+ | `296f786ddcf8a115ea40c26dc76eeac57436c59e` | `2026-12-09T08:08:27+01:00` | Large | multi/app | 1,211 | 191,267 |
| `aritchie/userdialogs` | 200-999 | `9325592beca7d2a496af5ab95bf7318ada8c882b` | `2025-06-05T13:09:52-04:00` | Small | multi/app | 110 | 5,810 |
| `QL-Win/QuickLook` | 10,000+ | `fb6c56d74a746fb393ed4c6517999dfb9337f45e` | `2026-12-09T18:15:02+08:00` | Medium | multi/app | 400 | 35,433 |
| `nilaoda/N_m3u8DL-RE` | 1,000-9,999 | `739eb8572d8a8a00cfc3701201607dbb1668dd5f` | `2026-11-23T22:57:11+08:00` | Medium | multi/app | 143 | 20,968 |
| `aspnet/AspNetKatana` | 200-999 | `096e22505b421acefdc34012f73c7762aedb5a82` | `2026-10-07T12:54:11-07:00` | Medium | multi/app | 454 | 27,430 |
| `BepInEx/BepInEx` | 1,000-9,999 | `dbc82f05b8ea34833de5b6a723eb60dd8398e0b1` | `2026-11-05T19:50:19+01:00` | Medium | multi/app | 116 | 10,196 |
| `LykosAI/StabilityMatrix` | 1,000-9,999 | `3e85ca63da1825952c4a8a3087e2e240bc7db580` | `2026-11-23T18:27:27-08:00` | Large | multi/app | 1,412 | 144,275 |
| `codeproject/CodeProject.AI-Server` | 200-999 | `e3468c831b169e27ed6c97f665f1efb48ab0285f` | `2025-05-23T19:45:07-04:00` | Medium | multi/app | 105 | 13,995 |
| `BCUninstaller/Bulk-Crap-Uninstaller` | 10,000+ | `30da609384c98ba6e35c6530129541ea4ff3970a` | `2026-09-08T01:26:20+02:00` | Large | multi/app | 477 | 53,197 |
| `AssetRipper/AssetRipper` | 1,000-9,999 | `f60b38cc3726ae8dd7097c5ad2744b6e4f35f893` | `2026-12-06T01:06:55-08:00` | Large | multi/app | 1,165 | 79,564 |
| `sbroenne/mcp-server-excel` | 200-999 | `f5914b6244cd04020be3b3df876209361c4668e4` | `2026-12-09T11:25:07+01:00` | Large | multi/app | 496 | 74,562 |
| `QuantConnect/Lean` | 10,000+ | `58c3d0e53eae4e39b51afab36c58bba6a5fdd680` | `2026-12-08T16:54:21+02:00` | Large | multi/app | 3,731 | 301,333 |
| `BornToBeRoot/NETworkManager` | 1,000-9,999 | `261e9f9202bda1ff289ccb323de18f4bf5a56500` | `2026-12-09T10:06:30Z` | Large | multi/app | 1,049 | 86,221 |
| `GtkSharp/GtkSharp` | 200-999 | `c01f5f97d0a0ac6367b1300519be682ca63de608` | `2025-08-19T13:27:04+02:00` | Medium | multi/app | 459 | 38,248 |
| `ntdevlabs/tiny11builder` | 10,000+ | `38f7ab6b1f177098c026a19b73ec84bca9c4b874` | `2026-10-30T16:44:22+02:00` | Small | multi/app | 52 | 8,238 |
| `JeffreySu/WeiXinMPSDK` | 1,000-9,999 | `622fd511e2df5954280992e6975b64bde1726be5` | `2026-12-05T11:41:43+08:00` | Large | multi/app | 2,124 | 144,957 |
| `2881099/FreeRedis` | 200-999 | `b685beb08c4e547aa49e956aee5bf48c031fc411` | `2026-09-29T22:43:14+08:00` | Medium | multi/app | 91 | 14,911 |
| `STranslate/STranslate` | 1,000-9,999 | `22eb74a685b78429692ce7f70169c656d01e39fb` | `2026-12-09T15:17:48+08:00` | Medium | multi/app | 359 | 39,721 |
| `Group3r/Group3r` | 200-999 | `3c4911ed65e09f0935ca4e684b72bf650233602f` | `2025-04-08T13:02:58+08:00` | Medium | multi/app | 144 | 13,835 |
| `ThreeMammals/Ocelot` | 1,000-9,999 | `d7ca7dbefbe3ef1e0701fb61113a7fc9373508ae` | `2026-12-07T11:48:31+03:00` | Medium | multi/app | 516 | 17,851 |
| `kevin-montrose/Sigil` | 200-999 | `186afec7168271a9a58f02143e21a6038944bc1b` | `2019-10-01T16:29:58-04:00` | Medium | single/library | 161 | 16,235 |
| `Mimetis/Dotmim.Sync` | 200-999 | `f4378baac80c262d820976e2f0fc3ba5fd70a487` | `2025-08-28T15:17:53+02:00` | Medium | multi/app | 426 | 41,198 |
| `gitextensions/gitextensions` | 1,000-9,999 | `232ffdc6f3591fbfab9209d04a5df548e79d22d0` | `2026-12-09T11:59:01+11:00` | Large | multi/app | 1,196 | 117,208 |
| `ical-org/ical.net` | 200-999 | `a22257038d48ccb88f41d35f18281edfb74b7132` | `2026-12-08T10:37:59+01:00` | Medium | multi/app | 179 | 13,261 |
| `BluePointLilac/ContextMenuManager` | 10,000+ | `55507155dd8e49c7ab4606da97f2af192d590dfe` | `2024-05-05T16:04:00+08:00` | Medium | single/app | 110 | 14,286 |
| `ZyperWave/ZyperWinOptimize` | 1,000-9,999 | `d20e78bbd906fa179e4cc9f5107b502da5967aa9` | `2025-10-07T12:01:28+08:00` | Small | single/app | 15 | 4,584 |
| `BlogEngine/BlogEngine.NET` | 200-999 | `95c84261ed94402f45094c1fda85afbbf6f4d833` | `2023-01-12T22:48:22+03:30` | Medium | multi/library | 333 | 40,133 |
| `lively-community/lively` | 10,000+ | `bbffe033a85e5b4b6f65e127bd01efef72ffa703` | `2026-12-02T11:32:33+01:00` | Medium | multi/app | 416 | 31,935 |
| `reactiveui/ReactiveUI` | 1,000-9,999 | `8e5f72ad1b46302e521faa25506d525180fc5e42` | `2026-12-09T12:27:59Z` | Medium | multi/app | 917 | 36,473 |
| `wudixiaop/ShaderlabVS` | 200-999 | `e8c78b16c92ebeab9a084fe02b1146851f6ec47b` | `2026-01-07T08:58:18+08:00` | Small | multi/app | 24 | 2,441 |
| `V1ck3s/octo-fiesta` | 200-999 | `fe01a582e9fa99aff68658177ab1707eeb82e7e2` | `2026-11-23T23:35:31+01:00` | Medium | single/app | 97 | 16,669 |
| `TGSAN/CMWTAT_Digital_Edition` | 10,000+ | `db2ff03fbf6e7a19d08f288c89729497d519da48` | `2026-09-20T17:33:36+08:00` | Small | multi/app | 17 | 6,394 |
| `maximmax42/Discord-CustomRP` | 200-999 | `a9400c0a27f4de5ab0f800ed45d516ed9f2603c1` | `2026-12-02T22:31:49+05:00` | Small | single/app | 13 | 3,061 |
| `ppy/osu` | 10,000+ | `64c6aab946ed666f5e954e1138daa4fa6e07cdc7` | `2026-12-10T02:54:05+09:00` | Large | multi/app | 3,767 | 305,613 |
| `beeradmoore/dlss-swapper` | 1,000-9,999 | `fa60fdb6c2df190023f7949e5f7053aadd48e98a` | `2026-12-06T16:41:44+11:00` | Medium | multi/app | 196 | 20,761 |
| `babalae/better-genshin-impact` | 10,000+ | `5d99958ea5c985605798c173b10802345aa5ee12` | `2026-12-10T02:28:23+08:00` | Large | multi/app | 1,873 | 217,186 |
| `EllanJiang/StarForce` | 200-999 | `d4ce803353f89852c4d58df65b2482a3b08eb11f` | `2021-08-09T21:53:58+08:00` | Small | single/library | 131 | 7,974 |
| `hellzerg/optimizer` | 10,000+ | `ca1b76381bb2cc287579fbef30a4151f592e81f0` | `2026-11-29T12:15:13+02:00` | Medium | single/app | 99 | 26,069 |
| `romanvht/ByeDPIManager` | 200-999 | `cab497c91f3d9d4d44741fd835a03b766defc1c7` | `2026-10-30T17:28:57+10:00` | Small | single/app | 31 | 2,860 |
| `TheAlgorithms/C-Sharp` | 1,000-9,999 | `6d3b02a6b026abe253e942fe0d84d1244b8fbeb1` | `2026-10-31T09:30:13+01:00` | Medium | multi/library | 325 | 16,261 |
| `TheAxelander/OpenBudgeteer` | 200-999 | `48eba0855d637f75364007f4e7912708b700e4d2` | `2026-11-05T12:28:36+01:00` | Medium | multi/app | 211 | 16,489 |
| `PixiEditor/PixiEditor` | 1,000-9,999 | `14e9caadfa5fb0ee05c4a1d127bbea55372dcbab` | `2026-11-23T15:07:17+01:00` | Large | multi/app | 2,056 | 141,570 |
| `uholeschak/ediabaslib` | 200-999 | `1088e16800f12a5ecb0e9c0aff9ce8d8db789427` | `2026-12-09T13:35:16+01:00` | Large | multi/app | 2,831 | 426,712 |
| `DapperLib/Dapper` | 10,000+ | `050288cf5c186af282848fbe760322c25de9a9ae` | `2026-12-07T12:09:28Z` | Medium | multi/app | 101 | 10,612 |
| `SixLabors/ImageSharp` | 1,000-9,999 | `c6708863a809188e8c8886732cf2d1994fbf6586` | `2026-12-09T16:49:43+10:00` | Large | single/library | 2,292 | 397,332 |
| `CoplayDev/unity-mcp` | 10,000+ | `19b66ecef4ac3a9be22a7a62ea21accb975c39e7` | `2026-11-17T10:17:42-05:00` | Large | single/library | 602 | 86,354 |
| `SebLague/Clouds` | 200-999 | `fcc997c40d36c7bedf95a294cd2136b8c5127009` | `2019-10-28T23:48:17+02:00` | Small | single/library | 34 | 6,051 |
| `Orbmu2k/nvidiaProfileInspector` | 1,000-9,999 | `7864606ed1ea036acded6907e715845243ee54cf` | `2026-12-05T21:26:43-03:00` | Medium | single/app | 109 | 17,234 |
| `nilaoda/N_m3u8DL-CLI` | 10,000+ | `985f6e57c33de552561edd8f7b141a69bd75484c` | `2023-06-03T17:30:51+08:00` | Small | single/app | 23 | 5,889 |
| `valheimPlus/ValheimPlus` | 200-999 | `24fd70709f5b48affcb337a9ddb1d185330e4d3a` | `2022-12-07T20:18:15+01:00` | Small | single/library | 115 | 8,221 |
| `CCob/BeaconEye` | 200-999 | `ab2622d505d5773bcf69dcee9b2ae1d7d461ae5e` | `2024-09-04T18:13:12+01:00` | Small | single/app | 13 | 2,813 |
| `misprit7/WireHead` | 200-999 | `e6009d010ca54ff43d04b44697accc7115807b9c` | `2025-03-16T22:50:56-04:00` | Small | single/library | 17 | 4,477 |
| `mob-sakai/ParticleEffectForUGUI` | 1,000-9,999 | `d3d52f0ba9eff5e170cbea967154709965d1d61e` | `2026-12-02T03:49:32Z` | Small | single/library | 32 | 4,968 |
| `frgnca/AudioDeviceCmdlets` | 200-999 | `26d08d30e9d804c016c994117f9b038b7d50da95` | `2022-05-28T14:23:28-04:00` | Small | single/library | 52 | 2,941 |
| `slipster216/VertexPaint` | 200-999 | `4a5335dca308623055e0f0954ffad3f0587d01ca` | `2020-07-10T13:02:31-04:00` | Small | single/library | 20 | 5,128 |
| `VedalAI/neuro-sdk` | 200-999 | `3957516556cf2185b3bdc21f1d3d6660e54186aa` | `2026-11-11T17:53:19Z` | Small | single/library | 55 | 2,824 |
| `dbrizov/NaughtyAttributes` | 1,000-9,999 | `577d0dcbff8b0d9afef164ac59bd84bc7f2fd66d` | `2026-09-16T19:24:19+03:00` | Small | single/library | 82 | 4,091 |
| `OndrejNepozitek/Edgar-Unity` | 200-999 | `15426945e47bed1a74fe35a486efa7ba97e57927` | `2026-07-30T08:21:25+02:00` | Small | single/library | 191 | 9,007 |
| `Unity-Technologies/ProjectTinySamples` | 200-999 | `1a807f7eb4fefe428ad90fa4d0fdb2e311f91c1b` | `2025-10-24T10:35:13-04:00` | Small | single/library | 210 | 7,677 |

## Roslyn native-parser audit

The Evaluation suite compared `codeint-lang-csharp` against the Roslyn native-parser oracle (`Microsoft.CodeAnalysis.CSharp` `5.12.0` running on `.NET` `10.0`) across all `82,633` tracked `.cs` files in the `100` panel repositories.

On the initial pre-fix build (`c0c3b38aad66`), `95` of `100` repositories passed and `6` files across `5` repositories were reported as unexpected unparsable files: `5` files carried repeated or mid-file UTF-8 byte-order marks (`\u{feff}`) and `1` file carried a Unicode soft hyphen (`\u{00ad}`), both valid C# Unicode `Cf` formatting characters under ECMA-334.
Fixing `plugins/languages/csharp/src/lexer.rs` at commit `667a53b6b3d9` (backed by a synthetic regression test in `plugins/languages/csharp/tests/integration/oracle_regressions.rs`) resolved all `6` files.

On the calibrated `667a53b6b3d9` build across all `100` repositories (`100` of `100` PASS):

| Measure | Matched | Expected (Roslyn) | Actual (codeint) | Recall | Precision |
| ------- | ------- | ----------------- | ---------------- | ------ | --------- |
| Functions | 835,328 | 835,415 | 835,375 | 99.98% | 99.99% |
| Decision points | 881,985 | 882,094 | 882,061 | 99.98% | 99.99% |
| Static imports | 351,686 | 351,732 | 351,686 | 99.98% | 100.00% |

- Oracle-unparsable files: `138` (primarily Visual Studio project template `.cs` files containing `$safeprojectname$` placeholders and intentional syntax-error fixtures).
- Unexpected unparsable files: `0`.
- Unmeasured files: `0`.

## Measurements

### Per Metric, over the 100 repositories

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| ------ | ------- | ---- | ------ | ------------------ | --------------- | --------------- | ------ | ------- |
| Erosion | 2 | 0.387 | 0.365 | 0.223 | 0.118 | 0.704 | 0.000 | 0.933 |
| Cognitive complexity | 2 | 0.316 | 0.291 | 0.193 | 0.116 | 0.578 | 0.000 | 0.848 |
| Verbosity | 4 | 0.004 | 0.003 | 0.004 | 0.001 | 0.010 | 0.000 | 0.022 |
| Duplication | 3 | 0.129 | 0.102 | 0.091 | 0.033 | 0.276 | 0.000 | 0.434 |
| Import cycles | 3 | 0.091 | 0.017 | 0.145 | 0.000 | 0.302 | 0.000 | 0.590 |

### Per repository, in the Production Source set

| Repository | Erosion | Cognitive complexity | Duplication | Verbosity | Import cycles |
| ---------- | ------- | -------------------- | ----------- | --------- | ------------- |
| `2dust/v2rayN` | 0.514 | 0.373 | 0.081 | 0.003 | 0.061 |
| `Unity-Technologies/HLODSystem` | 0.367 | 0.403 | 0.097 | 0.003 | 0.000 |
| `jellyfin/jellyfin` | 0.591 | 0.474 | 0.109 | 0.006 | 0.145 |
| `AutoDarkMode/Windows-Auto-Night-Mode` | 0.381 | 0.269 | 0.062 | 0.009 | 0.382 |
| `shadowsocks/shadowsocks-windows` | 0.173 | 0.124 | 0.071 | 0.011 | 0.590 |
| `MahApps/MahApps.Metro` | 0.254 | 0.261 | 0.297 | 0.003 | 0.157 |
| `PowerShell/PowerShell` | 0.555 | 0.536 | 0.136 | 0.009 | 0.010 |
| `restsharp/RestSharp` | 0.218 | 0.209 | 0.096 | 0.000 | 0.000 |
| `files-community/Files` | 0.364 | 0.297 | 0.116 | 0.006 | 0.020 |
| `lepoco/wpfui` | 0.194 | 0.157 | 0.061 | 0.002 | 0.160 |
| `ShareX/ShareX` | 0.380 | 0.297 | 0.113 | 0.002 | 0.152 |
| `FluentValidation/FluentValidation` | 0.794 | 0.204 | 0.285 | 0.009 | 0.000 |
| `huiyadanli/RevokeMsgPatcher` | 0.164 | 0.293 | 0.103 | 0.021 | 0.000 |
| `bchavez/Bogus` | 0.164 | 0.141 | 0.028 | 0.003 | 0.021 |
| `dotnet/aspnetcore` | 0.318 | 0.287 | 0.136 | 0.008 | 0.057 |
| `Perfare/Il2CppDumper` | 0.743 | 0.712 | 0.179 | 0.013 | 0.000 |
| `EasyHttp/EasyHttp` | 0.142 | 0.133 | 0.000 | 0.007 | 0.204 |
| `dotnet/yarp` | 0.367 | 0.324 | 0.155 | 0.005 | 0.268 |
| `linvi/tweetinvi` | 0.346 | 0.111 | 0.198 | 0.004 | 0.037 |
| `iOfficeAI/OfficeCLI` | 0.915 | 0.787 | 0.175 | 0.002 | 0.005 |
| `felixse/FluentTerminal` | 0.338 | 0.133 | 0.434 | 0.003 | 0.017 |
| `k1tbyte/Wand-Enhancer` | 0.208 | 0.187 | 0.000 | 0.000 | 0.115 |
| `LibreHardwareMonitor/LibreHardwareMonitor` | 0.695 | 0.465 | 0.083 | 0.002 | 0.143 |
| `DevToys-app/DevToys` | 0.150 | 0.165 | 0.135 | 0.006 | 0.017 |
| `reactiveui/refit` | 0.026 | 0.012 | 0.041 | 0.001 | 0.000 |
| `inthehand/32feet` | 0.245 | 0.239 | 0.194 | 0.004 | 0.015 |
| `AvaloniaUI/Avalonia` | 0.401 | 0.329 | 0.066 | 0.005 | 0.242 |
| `gibbed/SteamAchievementManager` | 0.284 | 0.224 | 0.056 | 0.002 | 0.000 |
| `ClassicDIY/ModbusTool` | 0.073 | 0.288 | 0.067 | 0.009 | 0.000 |
| `microsoft/calculator` | 0.318 | 0.244 | 0.070 | 0.005 | 0.000 |
| `git-ecosystem/git-credential-manager` | 0.227 | 0.185 | 0.077 | 0.005 | 0.066 |
| `microsoft/semantic-kernel` | 0.308 | 0.279 | 0.203 | 0.001 | 0.021 |
| `litedb-org/LiteDB` | 0.442 | 0.325 | 0.042 | 0.004 | 0.018 |
| `reactiveui/splat` | 0.000 | 0.000 | 0.299 | 0.001 | 0.000 |
| `BeyondDimension/SteamTools` | 0.392 | 0.302 | 0.040 | 0.005 | 0.005 |
| `SignalR/SignalR` | 0.065 | 0.144 | 0.077 | 0.009 | 0.185 |
| `andydbc/HologramShader` | 0.441 | 0.344 | 0.130 | 0.000 | 0.000 |
| `NickeManarin/ScreenToGif` | 0.525 | 0.409 | 0.205 | 0.002 | 0.070 |
| `HenJigg/wpf-abp` | 0.042 | 0.031 | 0.247 | 0.003 | 0.036 |
| `RayWangQvQ/BiliBiliToolPro` | 0.304 | 0.226 | 0.099 | 0.003 | 0.077 |
| `Unity-Technologies/UnityPlayground` | 0.159 | 0.193 | 0.098 | 0.003 | 0.000 |
| `icsharpcode/ILSpy` | 0.567 | 0.452 | 0.102 | 0.010 | 0.372 |
| `aritchie/userdialogs` | 0.000 | 0.000 | 0.106 | 0.002 | 0.000 |
| `QL-Win/QuickLook` | 0.452 | 0.378 | 0.190 | 0.002 | 0.013 |
| `nilaoda/N_m3u8DL-RE` | 0.765 | 0.632 | 0.048 | 0.000 | 0.175 |
| `aspnet/AspNetKatana` | 0.254 | 0.216 | 0.141 | 0.004 | 0.064 |
| `BepInEx/BepInEx` | 0.792 | 0.222 | 0.085 | 0.001 | 0.000 |
| `LykosAI/StabilityMatrix` | 0.283 | 0.219 | 0.081 | 0.001 | 0.407 |
| `codeproject/CodeProject.AI-Server` | 0.548 | 0.469 | 0.072 | 0.002 | 0.124 |
| `BCUninstaller/Bulk-Crap-Uninstaller` | 0.329 | 0.256 | 0.064 | 0.002 | 0.050 |
| `AssetRipper/AssetRipper` | 0.464 | 0.318 | 0.097 | 0.022 | 0.073 |
| `sbroenne/mcp-server-excel` | 0.493 | 0.396 | 0.120 | 0.000 | 0.032 |
| `QuantConnect/Lean` | 0.276 | 0.240 | 0.292 | 0.013 | 0.146 |
| `BornToBeRoot/NETworkManager` | 0.311 | 0.197 | 0.253 | 0.001 | 0.146 |
| `GtkSharp/GtkSharp` | 0.376 | 0.373 | 0.166 | 0.005 | 0.004 |
| `ntdevlabs/tiny11builder` | 0.530 | 0.334 | 0.011 | 0.000 | 0.000 |
| `JeffreySu/WeiXinMPSDK` | 0.276 | 0.214 | 0.385 | 0.004 | 0.038 |
| `2881099/FreeRedis` | 0.456 | 0.417 | 0.206 | 0.002 | 0.000 |
| `STranslate/STranslate` | 0.388 | 0.151 | 0.128 | 0.002 | 0.265 |
| `Group3r/Group3r` | 0.791 | 0.800 | 0.169 | 0.011 | 0.118 |
| `ThreeMammals/Ocelot` | 0.115 | 0.067 | 0.057 | 0.004 | 0.514 |
| `kevin-montrose/Sigil` | 0.699 | 0.491 | 0.288 | 0.001 | 0.000 |
| `Mimetis/Dotmim.Sync` | 0.543 | 0.403 | 0.331 | 0.011 | 0.005 |
| `gitextensions/gitextensions` | 0.329 | 0.278 | 0.033 | 0.003 | 0.117 |
| `ical-org/ical.net` | 0.118 | 0.045 | 0.071 | 0.004 | 0.508 |
| `BluePointLilac/ContextMenuManager` | 0.345 | 0.374 | 0.032 | 0.002 | 0.000 |
| `ZyperWave/ZyperWinOptimize` | 0.638 | 0.330 | 0.075 | 0.003 | 0.000 |
| `BlogEngine/BlogEngine.NET` | 0.276 | 0.336 | 0.112 | 0.008 | 0.000 |
| `lively-community/lively` | 0.300 | 0.261 | 0.111 | 0.011 | 0.026 |
| `reactiveui/ReactiveUI` | 0.005 | 0.000 | 0.184 | 0.002 | 0.003 |
| `wudixiaop/ShaderlabVS` | 0.399 | 0.413 | 0.085 | 0.008 | 0.000 |
| `V1ck3s/octo-fiesta` | 0.522 | 0.380 | 0.116 | 0.004 | 0.093 |
| `TGSAN/CMWTAT_Digital_Edition` | 0.690 | 0.578 | 0.064 | 0.001 | 0.000 |
| `maximmax42/Discord-CustomRP` | 0.553 | 0.445 | 0.009 | 0.001 | 0.000 |
| `ppy/osu` | 0.215 | 0.161 | 0.065 | 0.003 | 0.571 |
| `beeradmoore/dlss-swapper` | 0.599 | 0.579 | 0.187 | 0.007 | 0.388 |
| `babalae/better-genshin-impact` | 0.420 | 0.335 | 0.036 | 0.004 | 0.506 |
| `EllanJiang/StarForce` | 0.155 | 0.168 | 0.143 | 0.002 | 0.000 |
| `hellzerg/optimizer` | 0.451 | 0.339 | 0.109 | 0.000 | 0.000 |
| `romanvht/ByeDPIManager` | 0.173 | 0.117 | 0.011 | 0.000 | 0.000 |
| `TheAlgorithms/C-Sharp` | 0.015 | 0.012 | 0.079 | 0.003 | 0.000 |
| `TheAxelander/OpenBudgeteer` | 0.192 | 0.177 | 0.259 | 0.001 | 0.071 |
| `PixiEditor/PixiEditor` | 0.285 | 0.233 | 0.079 | 0.002 | 0.294 |
| `uholeschak/ediabaslib` | 0.638 | 0.510 | 0.313 | 0.004 | 0.000 |
| `DapperLib/Dapper` | 0.525 | 0.473 | 0.099 | 0.013 | 0.000 |
| `SixLabors/ImageSharp` | 0.628 | 0.647 | 0.234 | 0.001 | 0.386 |
| `CoplayDev/unity-mcp` | 0.610 | 0.484 | 0.121 | 0.003 | 0.000 |
| `SebLague/Clouds` | 0.466 | 0.483 | 0.092 | 0.003 | 0.000 |
| `Orbmu2k/nvidiaProfileInspector` | 0.148 | 0.144 | 0.073 | 0.001 | 0.275 |
| `nilaoda/N_m3u8DL-CLI` | 0.861 | 0.811 | 0.121 | 0.003 | 0.000 |
| `valheimPlus/ValheimPlus` | 0.600 | 0.477 | 0.128 | 0.005 | 0.017 |
| `CCob/BeaconEye` | 0.412 | 0.383 | 0.009 | 0.007 | 0.000 |
| `misprit7/WireHead` | 0.933 | 0.848 | 0.247 | 0.000 | 0.000 |
| `mob-sakai/ParticleEffectForUGUI` | 0.367 | 0.197 | 0.014 | 0.002 | 0.000 |
| `frgnca/AudioDeviceCmdlets` | 0.764 | 0.806 | 0.295 | 0.003 | 0.000 |
| `slipster216/VertexPaint` | 0.789 | 0.660 | 0.275 | 0.001 | 0.000 |
| `VedalAI/neuro-sdk` | 0.047 | 0.000 | 0.005 | 0.004 | 0.000 |
| `dbrizov/NaughtyAttributes` | 0.355 | 0.357 | 0.241 | 0.019 | 0.000 |
| `OndrejNepozitek/Edgar-Unity` | 0.359 | 0.222 | 0.092 | 0.004 | 0.000 |
| `Unity-Technologies/ProjectTinySamples` | 0.210 | 0.133 | 0.101 | 0.000 | 0.000 |

### Distribution notes

- Erosion (`11.8%` to `70.4%`) and Cognitive complexity (`11.6%` to `57.8%`) sit between PHP and Python, reflecting a mix of concise library models, ASP.NET Core services, and complex desktop or game-tooling state machines.
- Duplication (`3.3%` to `27.6%`) stays close to TypeScript, Dart, and Go; `using` and `global using` blocks are excluded from clone matching.
- Verbosity (`0.1%` to `1.0%`) stays narrow because the six C# Flagged line rules target only explicit redundant constructs.
- Import cycles (`0.0%` to `30.2%`, median `1.7%`) captures real namespace-folder cycles across multi-file namespaces while over half of the panel sits near zero.
- Every admitted repository remains in the panel without outlier trimming, as [ADR 0035](./0035-stratified-100-repository-reference-panels.md) requires.

## Decision

**The C# Language plugin publishes the 10th to 90th percentile of this stratified 100-repository panel as its Reference ranges for Erosion, Cognitive complexity, Verbosity, Duplication, and Import cycles.**
The source label reads `codeint stratified panel of 100 C# repositories, ADR 0048, eval/panels.json, 2026-12-10, commit 667a53b6b3d9`.

| Metric | Metric version | Reference range |
| ------ | -------------- | --------------- |
| Erosion | 2 | 0.118 to 0.704 |
| Cognitive complexity | 2 | 0.116 to 0.578 |
| Verbosity | 4 | 0.001 to 0.010 |
| Duplication | 3 | 0.033 to 0.276 |
| Import cycles | 3 | 0.000 to 0.302 |

- C# publishes no Hazards Reference range because `csharp` defines no Hazard line rules in v1 ([ADR 0047](./0047-csharp-lexer-namespaces-and-nuget.md)).
- `aspnet-core` and `ef-core` inherit the base C# Reference ranges until dedicated 50-repository Framework profile panels are calibrated in a future Spec.

## Considered options

- **Publish Reference ranges from the pre-fix `c0c3b38aad66` build with 6 unexpected unparsable files.**
  Rejected: fixing Unicode `Cf` formatting characters took one small lexer change, eliminated all 6 unexpected unparsable files across 82,633 files, and achieved 100/100 Roslyn oracle passes.
- **Calibrate separate 50-repository `aspnet-core` and `ef-core` Framework profile panels in this change.**
  Rejected: Spec #790 scopes this calibration to the base 100-repository C# panel, and separate Framework panels can be added later without changing the base ranges.
- **Reuse the older `2026-12-02` provenance date from the other eight languages.**
  Rejected: `codeint 0.10.3` did not contain the C# Language plugin; per-panel calibration provenance records the actual `2026-12-10` date and `667a53b6b3d9` binary commit honestly.

## Consequences

- `codeint check` displays calibrated C# Reference ranges next to C# Metrics in JSON, TOON, Markdown, and text reports.
- `docs/evaluation-summary.json` and `docs/evaluation.md` include the C# 100-repository panel alongside the other eight built-in languages and three calibrated Framework profiles (`1,027` panel entries across `1,018` unique repositories).
- No third-party source code, fixture, or text enters codeint; only repository names, pinned commits, selection metadata, and aggregate measurements are committed.
- Future changes to C# function extraction, Flagged line rules, Source set classification, or namespace import resolution require re-measuring the pinned C# panel and updating this record.

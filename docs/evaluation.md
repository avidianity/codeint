# codeint Evaluation

Original evaluation result: PASS.
Corpus measured on 2026-12-02.
Binary: `codeint 0.10.3` (commit `9e3f53053618`).
Manifest: `eval/panels.json` (1127 panel entries across 1118 unique repositories).
CI corpus workflow `.github/workflows/corpus-eval.yml` validates the separate 55-repository `eval/corpus.json` manifest (5 per covered built-in Language plugin) and does not run `eval/panels.json`.

## Machine profile

- Operating system: macos on aarch64
- CPU: Apple M5
- Logical CPUs: 10
- Memory: 32.0 GiB
- Runs per repository: 1

## Reference range panels

Each Reference range is the 10th to 90th percentile (linear interpolation) of the Production Source set ratios across the panel.
The standard deviation is the population standard deviation.
Erosion v4 calibration: measured on 2026-12-16 with `codeint 0.13.2` (commit `fa0fa001c651`) on `eval/panels.json`.
The Vue 2 panel uses the same pinned eladmin-web commit from the maintainer’s eladmin repository.
Performance, audit and oracle results come from the original evaluation.
Cognitive complexity v4 calibration: measured on 2026-12-16 with `codeint 0.13.2` (commit `fa0fa001c651`) on `eval/panels.json`.
Verbosity v5 calibration: measured on 2026-12-16 with `codeint 0.13.2` (commit `fa0fa001c651`) on `eval/panels.json`.
Duplication v4 calibration: measured on 2026-12-16 with `codeint 0.13.2` (commit `fa0fa001c651`) on `eval/panels.json`.
Import cycles v5 calibration: measured on 2026-12-16 with `codeint 0.13.2` (commit `fa0fa001c651`) on `eval/panels.json`.

### csharp

100 repositories: 30 Small, 40 Medium, 30 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 4 | 0.388 | 0.366 | 0.222 | 0.122 | 0.704 | 0.000 | 0.933 |
| Cognitive complexity | 4 | 0.316 | 0.291 | 0.191 | 0.116 | 0.578 | 0.000 | 0.848 |
| Verbosity | 5 | 0.005 | 0.004 | 0.005 | 0.001 | 0.012 | 0.000 | 0.023 |
| Duplication | 4 | 0.134 | 0.105 | 0.096 | 0.035 | 0.272 | 0.000 | 0.449 |
| Import cycles | 5 | 0.122 | 0.054 | 0.157 | 0.000 | 0.384 | 0.000 | 0.654 |

### dart

100 repositories: 30 Small, 40 Medium, 30 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 4 | 0.263 | 0.255 | 0.189 | 0.039 | 0.495 | 0.000 | 0.824 |
| Cognitive complexity | 4 | 0.195 | 0.180 | 0.154 | 0.000 | 0.378 | 0.000 | 0.823 |
| Verbosity | 5 | 0.004 | 0.002 | 0.006 | 0.000 | 0.011 | 0.000 | 0.033 |
| Duplication | 4 | 0.152 | 0.118 | 0.128 | 0.027 | 0.307 | 0.000 | 0.676 |
| Import cycles | 5 | 0.291 | 0.264 | 0.207 | 0.061 | 0.600 | 0.000 | 0.964 |

### go

100 repositories: 30 Small, 40 Medium, 30 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 4 | 0.518 | 0.520 | 0.170 | 0.304 | 0.746 | 0.149 | 0.924 |
| Cognitive complexity | 4 | 0.473 | 0.462 | 0.136 | 0.306 | 0.671 | 0.142 | 0.826 |
| Verbosity | 5 | 0.002 | 0.001 | 0.005 | 0.000 | 0.004 | 0.000 | 0.030 |
| Duplication | 4 | 0.127 | 0.096 | 0.120 | 0.034 | 0.286 | 0.000 | 0.787 |
| Import cycles | 5 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |

### php

100 repositories: 30 Small, 40 Medium, 30 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 4 | 0.337 | 0.359 | 0.204 | 0.064 | 0.591 | 0.000 | 0.769 |
| Cognitive complexity | 4 | 0.291 | 0.309 | 0.187 | 0.044 | 0.542 | 0.000 | 0.707 |
| Verbosity | 5 | 0.002 | 0.000 | 0.003 | 0.000 | 0.004 | 0.000 | 0.024 |
| Duplication | 4 | 0.121 | 0.083 | 0.107 | 0.025 | 0.214 | 0.000 | 0.691 |
| Import cycles | 5 | 0.047 | 0.009 | 0.075 | 0.000 | 0.133 | 0.000 | 0.451 |

### powershell

100 repositories: 30 Small, 43 Medium, 27 Large.
powershell calibration: measured on 2027-01-01 with `codeint 0.15.0` (commit `c751948e`) on `eval/panels.json`.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 4 | 0.769 | 0.800 | 0.175 | 0.540 | 0.962 | 0.000 | 0.993 |
| Cognitive complexity | 4 | 0.747 | 0.791 | 0.162 | 0.507 | 0.928 | 0.142 | 0.982 |
| Verbosity | 5 | 0.008 | 0.005 | 0.012 | 0.000 | 0.019 | 0.000 | 0.094 |
| Duplication | 4 | 0.253 | 0.175 | 0.226 | 0.021 | 0.625 | 0.005 | 0.965 |
| Import cycles | 5 | 0.001 | 0.000 | 0.007 | 0.000 | 0.000 | 0.000 | 0.065 |

### python

100 repositories: 30 Small, 40 Medium, 30 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 4 | 0.497 | 0.523 | 0.184 | 0.239 | 0.717 | 0.000 | 0.918 |
| Cognitive complexity | 4 | 0.461 | 0.480 | 0.154 | 0.249 | 0.637 | 0.000 | 0.812 |
| Verbosity | 5 | 0.005 | 0.003 | 0.007 | 0.000 | 0.011 | 0.000 | 0.051 |
| Duplication | 4 | 0.105 | 0.062 | 0.130 | 0.011 | 0.226 | 0.000 | 0.779 |
| Import cycles | 5 | 0.149 | 0.057 | 0.198 | 0.000 | 0.492 | 0.000 | 0.739 |

### rust

100 repositories: 30 Small, 40 Medium, 30 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 4 | 0.506 | 0.539 | 0.178 | 0.245 | 0.704 | 0.000 | 0.815 |
| Cognitive complexity | 4 | 0.378 | 0.379 | 0.163 | 0.176 | 0.585 | 0.000 | 0.766 |
| Verbosity | 5 | 0.002 | 0.001 | 0.003 | 0.000 | 0.005 | 0.000 | 0.025 |
| Duplication | 4 | 0.211 | 0.149 | 0.202 | 0.049 | 0.419 | 0.000 | 0.987 |
| Import cycles | 5 | 0.260 | 0.221 | 0.234 | 0.000 | 0.611 | 0.000 | 0.943 |

### shell

100 repositories: 30 Small, 48 Medium, 22 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 4 | 0.677 | 0.768 | 0.237 | 0.364 | 0.930 | 0.002 | 0.993 |
| Cognitive complexity | 4 | 0.544 | 0.615 | 0.237 | 0.218 | 0.828 | 0.002 | 0.903 |
| Verbosity | 5 | 0.012 | 0.003 | 0.026 | 0.000 | 0.031 | 0.000 | 0.158 |
| Duplication | 4 | 0.197 | 0.059 | 0.274 | 0.003 | 0.713 | 0.000 | 0.940 |

### sql

77 repositories: 30 Small, 26 Medium, 21 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 4 | 0.365 | 0.264 | 0.360 | 0.000 | 0.918 | 0.000 | 0.999 |
| Cognitive complexity | 4 | 0.428 | 0.437 | 0.359 | 0.000 | 0.902 | 0.000 | 1.000 |
| Verbosity | 5 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0.002 |
| Duplication | 4 | 0.419 | 0.350 | 0.354 | 0.000 | 0.955 | 0.000 | 0.986 |

### typescript-javascript

100 repositories: 30 Small, 40 Medium, 30 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 4 | 0.450 | 0.452 | 0.186 | 0.187 | 0.671 | 0.000 | 0.954 |
| Cognitive complexity | 4 | 0.326 | 0.326 | 0.160 | 0.121 | 0.532 | 0.000 | 0.888 |
| Verbosity | 5 | 0.000 | 0.000 | 0.001 | 0.000 | 0.002 | 0.000 | 0.004 |
| Duplication | 4 | 0.139 | 0.075 | 0.182 | 0.020 | 0.329 | 0.000 | 0.870 |
| Import cycles | 5 | 0.059 | 0.003 | 0.104 | 0.000 | 0.182 | 0.000 | 0.441 |

### typescript-javascript (react Framework profile)

50 repositories: 15 Small, 20 Medium, 15 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 4 | 0.313 | 0.291 | 0.191 | 0.054 | 0.566 | 0.000 | 0.806 |
| Cognitive complexity | 4 | 0.221 | 0.219 | 0.149 | 0.038 | 0.399 | 0.000 | 0.667 |
| Verbosity | 5 | 0.000 | 0.000 | 0.001 | 0.000 | 0.001 | 0.000 | 0.004 |
| Duplication | 4 | 0.155 | 0.096 | 0.184 | 0.028 | 0.363 | 0.007 | 0.843 |
| Import cycles | 5 | 0.058 | 0.012 | 0.098 | 0.000 | 0.202 | 0.000 | 0.422 |

### typescript-javascript (vue2 Framework profile)

50 repositories: 15 Small, 29 Medium, 6 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 4 | 0.227 | 0.197 | 0.166 | 0.025 | 0.479 | 0.000 | 0.595 |
| Cognitive complexity | 4 | 0.200 | 0.200 | 0.140 | 0.033 | 0.406 | 0.000 | 0.511 |
| Verbosity | 5 | 0.001 | 0.001 | 0.001 | 0.000 | 0.003 | 0.000 | 0.005 |
| Duplication | 4 | 0.143 | 0.109 | 0.147 | 0.023 | 0.280 | 0.000 | 0.920 |
| Import cycles | 5 | 0.042 | 0.001 | 0.074 | 0.000 | 0.128 | 0.000 | 0.306 |

### typescript-javascript (vue3 Framework profile)

50 repositories: 15 Small, 20 Medium, 15 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 4 | 0.230 | 0.203 | 0.156 | 0.042 | 0.438 | 0.000 | 0.631 |
| Cognitive complexity | 4 | 0.146 | 0.120 | 0.105 | 0.022 | 0.297 | 0.000 | 0.392 |
| Verbosity | 5 | 0.001 | 0.001 | 0.001 | 0.000 | 0.002 | 0.000 | 0.004 |
| Duplication | 4 | 0.146 | 0.109 | 0.154 | 0.022 | 0.306 | 0.003 | 0.876 |
| Import cycles | 5 | 0.110 | 0.031 | 0.159 | 0.000 | 0.325 | 0.000 | 0.676 |

## Native-parser recall and precision

A language fails when one of its facts fails, or when codeint cannot parse a file that the oracle parses.
A file that the oracle parses and codeint did not measure counts as a miss on every fact in it.

| Language | Oracle | Oracle-unparsable files | Unexpected unparsable files | Unmeasured files | Result |
| --- | --- | --- | --- | --- | --- |
| csharp | measured | 138 | 0 | 0 | PASS |
| dart | measured | 297 | 0 | 1 | PASS |
| go | measured | 5 | 0 | 11 | PASS |
| php | measured | 102 | 0 | 6 | PASS |
| powershell | measured | 552 | 2 | 47 | FAIL |
| python | measured | 33 | 0 | 12 | PASS |
| rust | no oracle | - | - | - | not checked |
| shell | no oracle | - | - | - | not checked |
| sql | no oracle | - | - | - | not checked |
| typescript-javascript | no oracle | - | - | - | not checked |

### Facts

Each fact has its own bar in every repository: 98% found and 98% correct.
Found is the share of the oracle's examples that codeint also reports, and correct is the share of codeint's reports that the oracle confirms.
A fact with no example in the pinned repositories passes only through its hand-written cases.

| Language | Fact | Found | Correct | Examples | Hand-written cases | Result |
| --- | --- | --- | --- | --- | --- | --- |
| csharp | functions | 99.99% (835376/835415) | 99.99% (835376/835390) | 835415 | - | PASS |
| csharp | decision points | 99.99% (882069/882094) | 99.99% (882069/882071) | 882094 | - | PASS |
| csharp | static imports | 100.00% (351730/351730) | 100.00% (351730/351730) | 351730 | - | PASS |
| dart | functions | 99.99% (969875/969939) | 99.99% (969875/969907) | 969939 | - | PASS |
| dart | decision points | 99.98% (732501/732643) | 99.98% (732501/732625) | 732643 | - | PASS |
| dart | static imports | 99.99% (276153/276160) | 100.00% (276153/276153) | 276160 | - | PASS |
| go | functions | 99.98% (418129/418197) | 100.00% (418129/418129) | 418197 | - | PASS |
| go | decision points | 99.98% (1311725/1311877) | 100.00% (1311725/1311725) | 1311877 | - | PASS |
| go | static imports | 99.98% (362279/362341) | 100.00% (362279/362279) | 362341 | - | PASS |
| php | functions | 99.99% (681967/681986) | 100.00% (681967/681967) | 681986 | - | PASS |
| php | decision points | 99.99% (646876/646911) | 99.99% (646876/646890) | 646911 | - | PASS |
| php | static imports | 99.99% (463290/463298) | 100.00% (463290/463290) | 463298 | - | PASS |
| powershell | functions | 99.65% (73559/73816) | 99.97% (73559/73576) | 73816 | - | FAIL: below the bar in Orange-Cyberdefense/GOAD, RamblingCookieMonster/PowerShell, danielbohannon/Invoke-Obfuscation, AutomatedLab/AutomatedLab, MicrosoftDocs/Virtualization-Documentation, In3x0rabl3/OSEP |
| powershell | decision points | 99.64% (583874/585925) | 99.81% (583874/584975) | 585925 | - | FAIL: below the bar in Orange-Cyberdefense/GOAD, danielbohannon/Invoke-Obfuscation, MicrosoftDocs/Virtualization-Documentation, In3x0rabl3/OSEP |
| powershell | static imports | 99.41% (11186/11252) | 99.93% (11186/11193) | 11252 | - | FAIL: below the bar in farag2/Sophia-Script-for-Windows, microsoft/WindowsDeveloperConfig, Al1ex/Pentest-tools, NetSPI/PowerUpSQL, AutomatedLab/AutomatedLab, PowerShellEmpire/PowerTools, PowershellFrameworkCollective/psframework |
| python | functions | 99.98% (448532/448615) | 99.99% (448532/448533) | 448615 | - | PASS |
| python | decision points | 99.89% (814551/815429) | 99.99% (814551/814570) | 815429 | - | PASS |
| python | static imports | 99.98% (234737/234771) | 100.00% (234737/234737) | 234771 | - | PASS |
| rust | functions | - | - | - | - | not checked: no Oracle compares it |
| rust | decision points | - | - | - | - | not checked: no Oracle compares it |
| rust | static imports | - | - | - | - | not checked: no Oracle compares it |
| shell | functions | - | - | - | - | not checked: no Oracle compares it |
| shell | decision points | - | - | - | - | not checked: no Oracle compares it |
| shell | static imports | - | - | - | - | not checked: the Language plugin does not report it |
| sql | functions | - | - | - | - | not checked: no Oracle compares it |
| sql | decision points | - | - | - | - | not checked: no Oracle compares it |
| sql | static imports | - | - | - | - | not checked: the Language plugin does not report it |
| typescript-javascript | functions | - | - | - | - | not checked: no Oracle compares it |
| typescript-javascript | decision points | - | - | - | - | not checked: no Oracle compares it |
| typescript-javascript | static imports | - | - | - | - | not checked: no Oracle compares it |

Files the dart oracle parses and codeint did not measure count as recall misses:

- `flutter/flutter engine/src/flutter/lib/web_ui/test/ui/paragraph_performance_test.dart`

Files the go oracle parses and codeint did not measure count as recall misses:

- `etcd-io/etcd client/v3/concurrency/example_election_test.go`
- `etcd-io/etcd client/v3/concurrency/example_mutex_test.go`
- `etcd-io/etcd client/v3/concurrency/example_stm_test.go`
- `etcd-io/etcd client/v3/example_auth_test.go`
- `etcd-io/etcd client/v3/example_cluster_test.go`
- `etcd-io/etcd client/v3/example_kv_test.go`
- `etcd-io/etcd client/v3/example_lease_test.go`
- `etcd-io/etcd client/v3/example_maintenance_test.go`
- `etcd-io/etcd client/v3/example_metrics_test.go`
- `etcd-io/etcd client/v3/example_test.go`
- `etcd-io/etcd client/v3/example_watch_test.go`

Files the php oracle parses and codeint did not measure count as recall misses:

- `symfony/symfony src/Symfony/Component/Cache/Traits/ValueWrapper.php`
- `symfony/symfony src/Symfony/Component/DependencyInjection/Tests/Fixtures/php/services8.php`
- `bcit-ci/CodeIgniter tests/codeigniter/core/Utf8_test.php`
- `phacility/phabricator scripts/manage_bulk.php`
- `open-telemetry/opentelemetry-php proto/otel/GPBMetadata/Opentelemetry/Proto/Metrics/Experimental/MetricsConfigService.php`
- `open-telemetry/opentelemetry-php proto/otel/GPBMetadata/Opentelemetry/Proto/Trace/V1/TraceConfig.php`

Files the powershell oracle parses and codeint did not measure count as recall misses:

- `Orange-Cyberdefense/GOAD ansible/roles/adcs_templates/files/ADCSTemplate/DSCResources/COMMUNITY_ADCSTemplate/COMMUNITY_ADCSTemplate.psm1`
- `Orange-Cyberdefense/GOAD ansible/roles/vulns/adcs_templates/files/ADCSTemplate/DSCResources/COMMUNITY_ADCSTemplate/COMMUNITY_ADCSTemplate.psm1`
- `RamblingCookieMonster/PowerShell Get-UACSetting.ps1`
- `samratashok/nishang Shells/Invoke-PowerShellWmi.ps1`
- `samratashok/nishang Utility/Add-Exfiltration.ps1`
- `danielbohannon/Invoke-Obfuscation Out-CompressedCommand.ps1`
- `danielbohannon/Invoke-Obfuscation Out-EncodedAsciiCommand.ps1`
- `danielbohannon/Invoke-Obfuscation Out-EncodedBXORCommand.ps1`
- `danielbohannon/Invoke-Obfuscation Out-EncodedBinaryCommand.ps1`
- `danielbohannon/Invoke-Obfuscation Out-EncodedHexCommand.ps1`
- `danielbohannon/Invoke-Obfuscation Out-EncodedOctalCommand.ps1`
- `danielbohannon/Invoke-Obfuscation Out-EncodedSpecialCharOnlyCommand.ps1`
- `danielbohannon/Invoke-Obfuscation Out-EncodedWhitespaceCommand.ps1`
- `danielbohannon/Invoke-Obfuscation Out-ObfuscatedStringCommand.ps1`
- `danielbohannon/Invoke-Obfuscation Out-ObfuscatedTokenCommand.ps1`
- `danielbohannon/Invoke-Obfuscation Out-PowerShellLauncher.ps1`
- `danielbohannon/Invoke-Obfuscation Out-SecureStringCommand.ps1`
- `LuemmelSec/Pentest-Tools-Collection tools/ActiveDirectory/Invoke-Rubeus.ps1`
- `Al1ex/Pentest-tools 集成工具/Nishang/Shells/Invoke-PowerShellWmi.ps1`
- `Al1ex/Pentest-tools 集成工具/Nishang/Utility/Add-Exfiltration.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/HyperV/PKI Custom.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/HyperV/PKI Simple.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/HyperV/PKI Two Tier - Workgroup and Domain - Custom Production Deployment.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/HyperV/PKI Two Tier - Workgroup and Domain - Typical Production Deployment.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/HyperV/Single 10 Client with Office, VS and Reflector.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/HyperV/Single 10 Client.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/HyperV/Single 2008R2 Server.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/HyperV/Single 2012R2 Server.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/HyperV/Single 81 Client with Office.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/HyperV/Single 81 Client.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/HyperV/SmallLab 2012R2 SQL.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/HyperV/SmallLab 2012R2 Single Client.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/HyperV/SmallLab 2012R2 Single Server.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/Introduction/02 Single Win10 Client (internet facing).ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/Introduction/03 PowerShell 5 on Windows 7.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/Introduction/04 Single domain-joined server.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/Introduction/07.1 Exchange 2013 Server and client, domain joined.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/Introduction/11 ISO Offline Patching.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/Introduction/12.1 Azure Single domain-joined server.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/Introduction/12.2 Azure SQL Server and client, domain joined.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/Scenarios/WinRM clients with SSL.ps1`
- `AutomatedLab/AutomatedLab LabSources/SampleScripts/Workshops/ADPowerShellWorkshopLab.ps1`
- `admindroid-community/powershell-scripts Teams Meeting Device Usage Report/TeamsMeetingDeviceUsageReport.ps1`
- `davehull/Kansa Modules/Config/Get-AMHealthStatus.ps1`
- `davehull/Kansa Modules/Config/Get-AMInfectionStatus.ps1`
- `davehull/Kansa Modules/Config/Get-Hotfix.ps1`
- `davehull/Kansa Modules/Config/Get-IIS.ps1`

Files the python oracle parses and codeint did not measure count as recall misses:

- `langchain-ai/langchain libs/langchain/tests/integration_tests/examples/non-utf8-encoding.py`
- `saulpw/visidata visidata/apps/galcon/__init__.py`
- `ansible/ansible lib/ansible/module_utils/ansible_release.py`
- `ansible/ansible lib/ansible/modules/systemd.py`
- `ansible/ansible test/lib/ansible_test/_internal/junit_xml.py`
- `ansible/ansible test/support/windows-integration/collections/ansible_collections/ansible/windows/plugins/action/win_copy.py`
- `ansible/ansible test/support/windows-integration/collections/ansible_collections/ansible/windows/plugins/modules/win_acl.py`
- `ansible/ansible test/support/windows-integration/collections/ansible_collections/ansible/windows/plugins/modules/win_copy.py`
- `ansible/ansible test/support/windows-integration/collections/ansible_collections/ansible/windows/plugins/modules/win_file.py`
- `ansible/ansible test/support/windows-integration/collections/ansible_collections/ansible/windows/plugins/modules/win_ping.py`
- `ansible/ansible test/support/windows-integration/collections/ansible_collections/ansible/windows/plugins/modules/win_shell.py`
- `ansible/ansible test/support/windows-integration/collections/ansible_collections/ansible/windows/plugins/modules/win_stat.py`

## Speed and memory

| Repository | Language | Declared bucket | Measured bucket | Production lines | Median wall time | Peak RSS | Production lines per second |
| --- | --- | --- | --- | --- | --- | --- | --- |
| morluto/rea | typescript-javascript | large | large | 878227 | 0.932 s | 1398.1 MiB | 942694 |
| keystonejs/keystone | typescript-javascript | large | large | 64285 | 0.073 s | 83.3 MiB | 884752 |
| sc-forks/solidity-coverage | typescript-javascript | small | small | 2366 | 0.024 s | 19.7 MiB | 97758 |
| aurora-opensource/streetscape.gl | typescript-javascript | medium | medium | 15481 | 0.055 s | 25.6 MiB | 280559 |
| gitkraken/vscode-gitlens | typescript-javascript | large | large | 455567 | 0.305 s | 443.8 MiB | 1493463 |
| affaan-m/ECC | typescript-javascript | large | large | 109036 | 0.263 s | 308.3 MiB | 414730 |
| deepseek-ai/deepseek-harness | typescript-javascript | large | large | 499150 | 1.310 s | 1389.0 MiB | 381022 |
| cloudflare/computer | typescript-javascript | large | large | 60576 | 0.072 s | 118.3 MiB | 845057 |
| swamp-club/swamp | typescript-javascript | large | large | 1672532 | 0.655 s | 1048.2 MiB | 2552365 |
| react/react | typescript-javascript | large | large | 137633 | 0.363 s | 321.0 MiB | 378752 |
| cloudflare/moltworker | typescript-javascript | small | small | 3988 | 0.009 s | 16.8 MiB | 434687 |
| haydenull/logseq-plugin-agenda | typescript-javascript | medium | medium | 16684 | 0.019 s | 23.5 MiB | 875619 |
| anomalyco/opencode | typescript-javascript | large | large | 866321 | 7.568 s | 1142.3 MiB | 114476 |
| guopenghui/obsidian-language-learner | typescript-javascript | small | small | 5513 | 0.011 s | 16.2 MiB | 509889 |
| vuejs/vue | typescript-javascript | medium | medium | 20865 | 0.029 s | 43.5 MiB | 709573 |
| open-slide/open-slide | typescript-javascript | large | large | 125745 | 0.055 s | 99.4 MiB | 2283057 |
| joBr99/nspanel-lovelace-ui | typescript-javascript | medium | medium | 40043 | 0.057 s | 99.9 MiB | 700127 |
| n8n-io/n8n | typescript-javascript | large | large | 2038940 | 2.923 s | 2900.1 MiB | 697593 |
| evolus/pencil | typescript-javascript | large | large | 73989 | 0.066 s | 89.1 MiB | 1112681 |
| lobehub/lobe-vidol | typescript-javascript | large | large | 79736 | 0.052 s | 64.8 MiB | 1535708 |
| firecrawl/firecrawl | typescript-javascript | large | large | 76503 | 0.112 s | 128.5 MiB | 682957 |
| oblador/react-native-animatable | typescript-javascript | small | small | 2053 | 0.009 s | 13.0 MiB | 226966 |
| appandflow/react-native-ease | typescript-javascript | small | small | 5639 | 0.691 s | 178.7 MiB | 8158 |
| DietrichGebert/ponytail | typescript-javascript | small | small | 3160 | 0.011 s | 21.6 MiB | 281324 |
| PierreBeucher/cloudypad | typescript-javascript | medium | medium | 14291 | 0.025 s | 33.1 MiB | 563889 |
| modem-dev/hunk | typescript-javascript | large | large | 132887 | 0.125 s | 224.1 MiB | 1059374 |
| microsoft/vscode | typescript-javascript | large | large | 2346633 | 3.452 s | 3616.5 MiB | 679884 |
| usekaneo/kaneo | typescript-javascript | large | large | 252983 | 0.227 s | 238.6 MiB | 1112142 |
| blocktronics/moebius | typescript-javascript | medium | medium | 21458 | 0.028 s | 41.9 MiB | 770380 |
| elie222/rakazo | typescript-javascript | large | large | 497908 | 0.576 s | 810.0 MiB | 864845 |
| clash-verge-rev/clash-verge-rev | typescript-javascript | medium | medium | 45752 | 0.059 s | 73.9 MiB | 769931 |
| DevExpress/testcafe | typescript-javascript | medium | medium | 41378 | 0.120 s | 173.5 MiB | 344668 |
| webdriverio/webdriverio | typescript-javascript | large | large | 105673 | 0.165 s | 199.8 MiB | 639021 |
| anthropics/claude-code | typescript-javascript | medium | medium | 25348 | 0.104 s | 51.5 MiB | 243365 |
| mattdelacdev/WOW | typescript-javascript | small | small | 7609 | 0.014 s | 18.3 MiB | 529276 |
| PicGo/PicGo-Core | typescript-javascript | medium | medium | 12133 | 0.017 s | 27.6 MiB | 710410 |
| hiteshchoudhary/apihub | typescript-javascript | medium | medium | 23655 | 0.025 s | 25.7 MiB | 934799 |
| swimlane/ngx-graph | typescript-javascript | small | small | 7429 | 0.015 s | 19.8 MiB | 482203 |
| iptv-org/iptv | typescript-javascript | small | small | 3762 | 0.011 s | 17.6 MiB | 329303 |
| kody-hq/kody | typescript-javascript | large | large | 862054 | 0.625 s | 671.4 MiB | 1380332 |
| vercel/next.js | typescript-javascript | large | large | 1148860 | 18.160 s | 1919.1 MiB | 63264 |
| sghall/resonance | typescript-javascript | small | small | 4507 | 0.010 s | 16.9 MiB | 437138 |
| jae-jae/Camtd | typescript-javascript | medium | medium | 17893 | 0.501 s | 218.6 MiB | 35720 |
| garrytan/gstack | typescript-javascript | large | large | 150277 | 0.399 s | 679.9 MiB | 376249 |
| stablyai/orca | typescript-javascript | large | large | 3455327 | 3.279 s | 2467.2 MiB | 1053851 |
| reactjs/zh-hans.react.dev | typescript-javascript | medium | medium | 46030 | 0.072 s | 47.6 MiB | 638415 |
| excalidraw/excalidraw | typescript-javascript | large | large | 129323 | 0.068 s | 96.5 MiB | 1895300 |
| anvaka/city-roads | typescript-javascript | small | small | 2711 | 0.012 s | 14.0 MiB | 224782 |
| LING71671/Open-ClaudeCode | typescript-javascript | large | large | 420498 | 4.455 s | 706.5 MiB | 94387 |
| shadcn-ui/ui | typescript-javascript | large | large | 415871 | 0.425 s | 409.2 MiB | 979155 |
| Denrox/nestjs-microservices-example | typescript-javascript | small | small | 2308 | 0.011 s | 14.8 MiB | 201908 |
| earendil-works/pi | typescript-javascript | large | large | 338013 | 0.376 s | 590.2 MiB | 898833 |
| nodejs/node | typescript-javascript | large | large | 354321 | 2.331 s | 1410.9 MiB | 152027 |
| purifycss/purifycss | typescript-javascript | small | small | 2022 | 0.010 s | 15.0 MiB | 199072 |
| seo-skills/seo-audit-skill | typescript-javascript | large | large | 59183 | 0.038 s | 53.5 MiB | 1548540 |
| TauricResearch/TradingAgents | typescript-javascript | medium | medium | 27453 | 0.022 s | 43.6 MiB | 1245660 |
| a-ghorbani/pocketpal-ai | typescript-javascript | large | large | 100676 | 0.117 s | 162.0 MiB | 862726 |
| Leonxlnx/taste-skill | typescript-javascript | medium | medium | 37977 | 0.057 s | 85.1 MiB | 666386 |
| ChrisAbdo/MotionVariants | typescript-javascript | small | small | 4167 | 0.009 s | 14.7 MiB | 485610 |
| addyosmani/agent-skills | typescript-javascript | small | small | 5321 | 0.012 s | 19.8 MiB | 444472 |
| codebymitch/TitanBot | typescript-javascript | medium | medium | 44312 | 0.025 s | 40.5 MiB | 1802097 |
| DataV-Team/DataV-React | typescript-javascript | small | small | 4511 | 0.009 s | 16.2 MiB | 506740 |
| yang991178/fluent-reader | typescript-javascript | medium | medium | 16354 | 0.778 s | 53.1 MiB | 21020 |
| mulaRahul/keyviz | typescript-javascript | small | small | 8592 | 0.019 s | 27.3 MiB | 459703 |
| shahabyazdi/react-multi-date-picker | typescript-javascript | medium | medium | 17903 | 0.013 s | 21.9 MiB | 1352165 |
| Netflix-Skunkworks/sketchy | typescript-javascript | small | small | 2703 | 0.010 s | 15.1 MiB | 267984 |
| star-history/star-history | typescript-javascript | small | small | 7060 | 0.019 s | 18.1 MiB | 362371 |
| bevacqua/react-dragula | typescript-javascript | medium | medium | 11927 | 0.019 s | 23.6 MiB | 634961 |
| axios/axios | typescript-javascript | small | small | 8576 | 0.029 s | 39.9 MiB | 293455 |
| sindresorhus/ora | typescript-javascript | small | small | 4447 | 0.011 s | 16.0 MiB | 416563 |
| modelcontextprotocol/modelcontextprotocol | typescript-javascript | small | small | 6393 | 0.018 s | 21.5 MiB | 353236 |
| jenissimo/unfake.js | typescript-javascript | small | small | 4207 | 0.023 s | 35.3 MiB | 184156 |
| zuiidea/antd-admin | typescript-javascript | medium | medium | 10417 | 0.019 s | 26.9 MiB | 541546 |
| dreamhunter2333/chatgpt-tarot-divination | typescript-javascript | small | small | 2989 | 0.009 s | 16.9 MiB | 324357 |
| GoogleCloudPlatform/knowledge-catalog | typescript-javascript | medium | medium | 36146 | 0.047 s | 98.1 MiB | 768208 |
| runtipi/runtipi | typescript-javascript | medium | medium | 25843 | 0.043 s | 54.1 MiB | 606850 |
| OpenCut-app/OpenCut | typescript-javascript | small | small | 6539 | 0.013 s | 19.9 MiB | 492818 |
| bpmn-io/bpmn-js | typescript-javascript | medium | medium | 17481 | 0.037 s | 62.0 MiB | 474687 |
| Raathigesh/fabulous | typescript-javascript | small | small | 3136 | 0.011 s | 15.2 MiB | 280528 |
| sinonjs/sinon | typescript-javascript | small | small | 4942 | 0.023 s | 34.6 MiB | 217455 |
| tailwindlabs/tailwindcss | typescript-javascript | medium | medium | 32288 | 0.062 s | 82.4 MiB | 520999 |
| githubdulong/Script | typescript-javascript | medium | medium | 17260 | 0.037 s | 54.1 MiB | 465849 |
| voidcosmos/npkill | typescript-javascript | small | small | 8582 | 0.013 s | 21.9 MiB | 682219 |
| puppeteer/puppeteer | typescript-javascript | medium | medium | 45921 | 0.048 s | 74.6 MiB | 959948 |
| louislam/uptime-kuma | typescript-javascript | medium | medium | 39388 | 0.036 s | 56.1 MiB | 1097384 |
| microsoft/fast | typescript-javascript | medium | medium | 25172 | 0.078 s | 91.2 MiB | 322336 |
| nexu-io/codex-slides | typescript-javascript | medium | medium | 32212 | 0.019 s | 37.4 MiB | 1695837 |
| zulip/zulip-desktop | typescript-javascript | small | small | 6618 | 0.010 s | 17.7 MiB | 696018 |
| Egonex-AI/Understand-Anything | typescript-javascript | medium | medium | 33734 | 0.104 s | 72.7 MiB | 325082 |
| adamwdraper/Numeral-js | typescript-javascript | small | small | 4554 | 0.017 s | 21.7 MiB | 265152 |
| modelcontextprotocol/servers | typescript-javascript | medium | medium | 18539 | 0.030 s | 56.0 MiB | 610451 |
| margelo/react-native-vision-camera | typescript-javascript | medium | medium | 12773 | 0.033 s | 28.4 MiB | 388709 |
| ChatGPTNextWeb/NextChat | typescript-javascript | medium | medium | 37605 | 0.053 s | 42.7 MiB | 709066 |
| taskforcesh/bullmq | typescript-javascript | medium | medium | 20633 | 0.210 s | 156.8 MiB | 98341 |
| pastelsky/bundlephobia | typescript-javascript | medium | medium | 30877 | 0.043 s | 38.7 MiB | 724948 |
| unicity-sphere/sphere | typescript-javascript | medium | medium | 40348 | 0.066 s | 66.5 MiB | 612620 |
| ntegrals/openbrowser | typescript-javascript | medium | medium | 13870 | 0.026 s | 22.4 MiB | 540514 |
| ruanyf/webpack-demos | typescript-javascript | medium | medium | 48622 | 0.117 s | 105.8 MiB | 413812 |
| Fission-AI/OpenSpec | typescript-javascript | medium | medium | 36481 | 0.076 s | 117.4 MiB | 478071 |
| Eugeny/tabby | typescript-javascript | medium | medium | 26691 | 0.120 s | 45.5 MiB | 221595 |
| ultraworkers/claw-code | rust | large | large | 66932 | 0.195 s | 131.4 MiB | 343390 |
| SeaQL/sea-orm | rust | large | large | 71106 | 0.273 s | 207.8 MiB | 260223 |
| farion1231/cc-switch | rust | large | large | 180756 | 0.378 s | 337.4 MiB | 477735 |
| chenxiaolong/avbroot | rust | medium | medium | 21705 | 0.040 s | 53.2 MiB | 541524 |
| openai/codex | rust | large | large | 923524 | 3.375 s | 1712.0 MiB | 273646 |
| pkgxdev/pkgx | rust | small | small | 2566 | 0.012 s | 17.9 MiB | 214976 |
| rustdesk/rustdesk | rust | large | large | 153705 | 0.187 s | 219.2 MiB | 822816 |
| funstory-ai/BabelDOC | rust | medium | medium | 40655 | 0.088 s | 120.0 MiB | 460637 |
| lanyeeee/copymanga-downloader | rust | small | small | 5410 | 0.020 s | 26.5 MiB | 273837 |
| ki-editor/ki-editor | rust | large | large | 57827 | 0.080 s | 113.1 MiB | 721290 |
| pbakaus/impeccable | rust | large | large | 174633 | 0.880 s | 705.5 MiB | 198439 |
| H-M-H/Weylus | rust | small | small | 5631 | 0.073 s | 25.6 MiB | 77440 |
| estuary/flow | rust | large | large | 218496 | 0.836 s | 861.7 MiB | 261264 |
| tauri-apps/tauri | rust | large | large | 72342 | 0.134 s | 133.5 MiB | 539069 |
| messense/jieba-rs | rust | small | small | 2721 | 0.016 s | 23.0 MiB | 168884 |
| jely2002/youtube-dl-gui | rust | small | small | 8544 | 0.029 s | 33.7 MiB | 293479 |
| matthiaskrgr/cargo-cache | rust | small | small | 6072 | 0.018 s | 27.5 MiB | 336023 |
| lune-org/lune | rust | medium | medium | 16834 | 0.036 s | 38.7 MiB | 473328 |
| FyroxEngine/Fyrox | rust | large | large | 208676 | 0.253 s | 268.0 MiB | 823438 |
| zed-industries/zed | rust | large | large | 990700 | 2.186 s | 1303.8 MiB | 453221 |
| bottlerocket-os/bottlerocket | rust | small | small | 9590 | 0.056 s | 30.9 MiB | 171189 |
| astral-sh/uv | rust | large | large | 202794 | 0.841 s | 471.3 MiB | 241233 |
| linebender/druid | rust | medium | medium | 39982 | 0.066 s | 80.2 MiB | 606045 |
| GaoSSR/best-claude-hud | rust | small | small | 8948 | 0.024 s | 31.1 MiB | 369627 |
| rtk-ai/rtk | rust | large | large | 85424 | 0.151 s | 172.7 MiB | 563914 |
| loco-rs/loco | rust | medium | medium | 28842 | 0.080 s | 78.2 MiB | 358633 |
| unionlabs/union | rust | large | large | 181032 | 1.952 s | 1280.8 MiB | 92759 |
| bbqsrc/cargo-ndk | rust | small | small | 2131 | 0.015 s | 16.3 MiB | 144318 |
| dani-garcia/vaultwarden | rust | medium | medium | 31443 | 0.069 s | 79.4 MiB | 456704 |
| skymanbp/autoshade | rust | large | large | 101641 | 0.323 s | 285.3 MiB | 314226 |
| BurntSushi/ripgrep | rust | medium | medium | 25014 | 0.070 s | 82.5 MiB | 358630 |
| humblepenguinn/envio | rust | small | small | 5089 | 0.019 s | 20.8 MiB | 271579 |
| ccfddl/ccf-deadlines | rust | small | small | 8344 | 0.026 s | 37.3 MiB | 322829 |
| image-rs/imageproc | rust | small | small | 9145 | 0.029 s | 42.0 MiB | 320629 |
| openinterpreter/openinterpreter | rust | large | large | 752904 | 2.153 s | 1310.9 MiB | 349724 |
| qarmin/szyszka | rust | small | small | 3070 | 0.013 s | 20.5 MiB | 236626 |
| alacritty/alacritty | rust | medium | medium | 20755 | 0.039 s | 54.1 MiB | 528422 |
| paradedb/paradedb | rust | large | large | 155080 | 0.276 s | 270.3 MiB | 561812 |
| winnow-rs/winnow | rust | medium | medium | 11538 | 0.042 s | 59.3 MiB | 276957 |
| jpochyla/psst | rust | medium | medium | 19116 | 0.034 s | 39.7 MiB | 568083 |
| k06a/macpow | rust | small | small | 7311 | 0.022 s | 28.4 MiB | 334577 |
| databendlabs/databend | rust | large | large | 673349 | 1.299 s | 875.8 MiB | 518160 |
| apollographql/router | rust | large | large | 228867 | 0.421 s | 370.6 MiB | 543113 |
| tw93/Pake | rust | small | small | 9868 | 0.031 s | 45.7 MiB | 320186 |
| 1Password/arboard | rust | small | small | 2592 | 0.013 s | 20.3 MiB | 206203 |
| sharkdp/bat | rust | small | small | 8634 | 0.093 s | 56.4 MiB | 92756 |
| omerbenamram/evtx | rust | medium | medium | 16971 | 0.069 s | 58.4 MiB | 246645 |
| FuelLabs/sway | rust | large | large | 177626 | 0.283 s | 226.0 MiB | 626868 |
| actix/actix | rust | small | small | 5523 | 0.021 s | 26.8 MiB | 263749 |
| torrentplayer/torrentplayer | rust | medium | medium | 37094 | 0.086 s | 90.2 MiB | 429984 |
| starship/starship | rust | medium | medium | 20476 | 0.050 s | 54.7 MiB | 411224 |
| storytold/effectcraft | rust | large | large | 296619 | 0.762 s | 685.1 MiB | 389506 |
| superradcompany/microsandbox | rust | large | large | 302529 | 0.792 s | 484.1 MiB | 382205 |
| wasm-bindgen/wasm-bindgen | rust | large | large | 295349 | 0.941 s | 610.2 MiB | 314021 |
| LLukas22/Jellyswarrm | rust | medium | medium | 44746 | 0.075 s | 80.6 MiB | 598787 |
| typst/typst | rust | large | large | 95614 | 0.166 s | 166.4 MiB | 577498 |
| kata-containers/kata-containers | rust | large | large | 139677 | 0.339 s | 274.9 MiB | 411973 |
| EpicGames/lore | rust | large | large | 331667 | 1.194 s | 978.6 MiB | 277766 |
| crocuda/pipelight | rust | small | small | 6469 | 0.022 s | 24.8 MiB | 296008 |
| FuelLabs/fuel-core | rust | large | large | 98333 | 0.168 s | 146.5 MiB | 585484 |
| spacejam/sled | rust | small | small | 6000 | 0.020 s | 32.9 MiB | 306671 |
| bytestring-net/bevy_lunex | rust | small | small | 4635 | 0.026 s | 36.0 MiB | 175516 |
| Morganamilo/paru | rust | medium | medium | 10753 | 0.040 s | 42.6 MiB | 265640 |
| yuxino/Mimi | rust | large | large | 77176 | 0.253 s | 197.9 MiB | 305062 |
| vercel-labs/agent-browser | rust | large | large | 93180 | 1.392 s | 269.9 MiB | 66939 |
| pydantic/monty | rust | large | large | 142931 | 0.376 s | 326.9 MiB | 379657 |
| mfontanini/presenterm | rust | medium | medium | 16815 | 0.030 s | 43.1 MiB | 562635 |
| j178/prek | rust | medium | medium | 34936 | 0.072 s | 77.0 MiB | 482815 |
| rust-num/num-traits | rust | small | small | 3784 | 0.018 s | 28.0 MiB | 215954 |
| clojure-rs/ClojureRS | rust | small | small | 4995 | 0.017 s | 24.0 MiB | 298187 |
| vi/websocat | rust | small | small | 9867 | 0.019 s | 28.4 MiB | 526695 |
| sharkdp/fd | rust | small | small | 3373 | 0.017 s | 24.7 MiB | 199792 |
| crossbeam-rs/crossbeam | rust | medium | medium | 13785 | 0.052 s | 70.4 MiB | 264566 |
| tower-rs/tower-http | rust | medium | medium | 13371 | 0.035 s | 45.1 MiB | 384319 |
| RustCrypto/AEADs | rust | small | small | 4486 | 0.027 s | 39.1 MiB | 165281 |
| Leafwing-Studios/leafwing-input-manager | rust | small | small | 7882 | 0.030 s | 37.0 MiB | 266720 |
| FuelLabs/fuels-rs | rust | medium | medium | 16058 | 0.048 s | 51.5 MiB | 337465 |
| Nazariglez/notan | rust | medium | medium | 18640 | 0.037 s | 43.8 MiB | 498204 |
| unicity-aos/aos-ce | rust | medium | medium | 37509 | 0.077 s | 79.2 MiB | 484907 |
| anza-xyz/pinocchio | rust | medium | medium | 17271 | 0.045 s | 58.6 MiB | 383927 |
| pop-os/libcosmic | rust | medium | medium | 45933 | 0.074 s | 68.8 MiB | 617428 |
| neon-bindings/neon | rust | medium | medium | 13868 | 0.057 s | 44.8 MiB | 245109 |
| RoaringBitmap/roaring-rs | rust | small | small | 8686 | 0.032 s | 39.6 MiB | 268106 |
| Ruddle/Fomos | rust | small | small | 6856 | 0.015 s | 24.8 MiB | 457943 |
| fwdai/rowel | rust | medium | medium | 45674 | 0.130 s | 139.7 MiB | 350499 |
| cjpais/Handy | rust | medium | medium | 23081 | 0.049 s | 61.8 MiB | 467981 |
| cross-rs/cross | rust | medium | medium | 11551 | 0.026 s | 38.5 MiB | 452309 |
| pls-rs/pls | rust | small | small | 3981 | 0.017 s | 23.5 MiB | 231068 |
| AlexsJones/llmfit | rust | medium | medium | 37486 | 0.071 s | 110.2 MiB | 526492 |
| zerobrewhq/zerobrew | rust | medium | medium | 14252 | 0.036 s | 44.6 MiB | 394327 |
| paperclip-rs/paperclip | rust | medium | medium | 13889 | 0.037 s | 44.0 MiB | 378823 |
| ck-zhang/reddix | rust | medium | medium | 16789 | 0.051 s | 49.4 MiB | 329344 |
| fujiapple852/trippy | rust | medium | medium | 17119 | 0.040 s | 56.0 MiB | 430857 |
| alloy-rs/core | rust | medium | medium | 32530 | 0.075 s | 80.7 MiB | 434005 |
| napi-rs/napi-rs | rust | medium | medium | 48962 | 0.898 s | 260.3 MiB | 54498 |
| jeremychone/rust-genai | rust | medium | medium | 18076 | 0.051 s | 54.3 MiB | 357119 |
| tokio-rs/axum | rust | medium | medium | 16103 | 0.065 s | 61.3 MiB | 246825 |
| rust-lang/rustup | rust | medium | medium | 15159 | 0.052 s | 65.7 MiB | 294137 |
| actix/actix-web | rust | medium | medium | 36952 | 0.085 s | 91.4 MiB | 434834 |
| tokio-rs/tracing | rust | medium | medium | 23328 | 0.074 s | 82.2 MiB | 315167 |
| coollabsio/coolify | php | large | large | 227555 | 9.880 s | 624.3 MiB | 23032 |
| kanboard/kanboard | php | large | large | 117429 | 1.112 s | 188.1 MiB | 105573 |
| bobthecow/psysh | php | medium | medium | 36911 | 0.056 s | 58.3 MiB | 663255 |
| laravel/framework | php | large | large | 132960 | 0.404 s | 304.2 MiB | 328799 |
| googleapis/google-api-php-client | php | small | small | 3169 | 0.012 s | 15.2 MiB | 270705 |
| symfony/console | php | medium | medium | 17886 | 0.033 s | 43.8 MiB | 536003 |
| nuxsmin/sysPass | php | large | large | 61038 | 0.234 s | 177.2 MiB | 261301 |
| symfony/symfony | php | large | large | 1030120 | 1.314 s | 1124.5 MiB | 784186 |
| doctrine/dbal | php | medium | medium | 31726 | 0.035 s | 39.2 MiB | 899494 |
| composer/composer | php | large | large | 50034 | 0.046 s | 52.7 MiB | 1087390 |
| pterodactyl/panel | php | medium | medium | 26410 | 0.795 s | 178.7 MiB | 33205 |
| SolidInvoice/SolidInvoice | php | large | large | 68748 | 0.143 s | 109.6 MiB | 480239 |
| monicahq/monica | php | large | large | 171658 | 0.302 s | 255.5 MiB | 568999 |
| firefly-iii/firefly-iii | php | large | large | 109763 | 0.680 s | 160.0 MiB | 161343 |
| krayin/laravel-crm | php | large | large | 59939 | 0.560 s | 206.4 MiB | 106956 |
| dingo/api | php | small | small | 4250 | 0.013 s | 14.8 MiB | 316690 |
| livewire/livewire | php | medium | medium | 21413 | 0.079 s | 59.3 MiB | 271175 |
| RSS-Bridge/rss-bridge | php | large | large | 74110 | 0.034 s | 54.1 MiB | 2203496 |
| guzzle/guzzle | php | medium | medium | 12931 | 0.050 s | 49.0 MiB | 256602 |
| phpDocumentor/ReflectionDocBlock | php | small | small | 3222 | 0.013 s | 15.7 MiB | 249466 |
| PHPMailer/PHPMailer | php | small | small | 5717 | 0.014 s | 18.0 MiB | 395304 |
| PrestaShop/PrestaShop | php | large | large | 385016 | 2.369 s | 785.6 MiB | 162550 |
| DesignPatternsPHP/DesignPatternsPHP | php | small | small | 2018 | 0.018 s | 12.7 MiB | 109340 |
| matomo-org/matomo | php | large | large | 273264 | 2.996 s | 675.4 MiB | 91219 |
| solidtime-io/solidtime | php | medium | medium | 25908 | 4.167 s | 149.1 MiB | 6217 |
| phpDocumentor/TypeResolver | php | small | small | 2654 | 0.067 s | 51.6 MiB | 39852 |
| TasmoAdmin/TasmoAdmin | php | small | small | 6382 | 0.019 s | 23.1 MiB | 343809 |
| Seldaek/monolog | php | small | small | 8691 | 0.017 s | 20.2 MiB | 526451 |
| sebastianbergmann/phpunit | php | large | large | 85993 | 0.314 s | 124.5 MiB | 274192 |
| fruitcake/laravel-debugbar | php | small | small | 5231 | 0.015 s | 19.8 MiB | 354108 |
| sebastianbergmann/php-code-coverage | php | medium | medium | 16042 | 0.046 s | 46.1 MiB | 348791 |
| ellite/Wallos | php | medium | medium | 46835 | 1.895 s | 77.0 MiB | 24713 |
| FTXInfotech/laravel-adminpanel | php | medium | medium | 12612 | 0.491 s | 359.9 MiB | 25672 |
| bcit-ci/CodeIgniter | php | medium | medium | 28489 | 0.023 s | 34.6 MiB | 1258186 |
| nikic/PHP-Parser | php | medium | medium | 17251 | 0.048 s | 48.2 MiB | 361053 |
| owncloud/core | php | large | large | 116050 | 0.221 s | 238.5 MiB | 525957 |
| commerceguys/addressing | php | small | small | 5217 | 0.011 s | 17.0 MiB | 489966 |
| koel/koel | php | medium | medium | 41428 | 0.113 s | 101.7 MiB | 366743 |
| cakephp/cakephp | php | large | large | 77300 | 0.137 s | 171.4 MiB | 563321 |
| aimeos/aimeos-laravel | php | small | small | 2500 | 0.010 s | 13.3 MiB | 241709 |
| briannesbitt/Carbon | php | medium | medium | 30625 | 0.077 s | 92.1 MiB | 395491 |
| symfony/http-foundation | php | small | small | 9108 | 0.019 s | 23.7 MiB | 470184 |
| Sylius/Sylius | php | large | large | 172192 | 0.388 s | 233.2 MiB | 443794 |
| getgrav/grav | php | large | large | 70378 | 0.162 s | 85.1 MiB | 434795 |
| swlib/saber | php | small | small | 2334 | 0.009 s | 12.0 MiB | 272634 |
| phpspec/prophecy | php | small | small | 9821 | 0.015 s | 16.1 MiB | 647976 |
| grokability/snipe-it | php | large | large | 583444 | 3.610 s | 614.2 MiB | 161605 |
| barryvdh/laravel-ide-helper | php | small | small | 3677 | 0.018 s | 17.4 MiB | 205812 |
| crater-invoice-inc/crater | php | medium | medium | 29109 | 11.247 s | 563.1 MiB | 2588 |
| osgochina/swoole-crontab | php | small | small | 4970 | 1.530 s | 285.7 MiB | 3248 |
| opencart/opencart | php | large | large | 92137 | 13.461 s | 1442.1 MiB | 6845 |
| zdhxiong/mdclub | php | medium | medium | 11555 | 0.016 s | 22.5 MiB | 719504 |
| Intervention/image | php | medium | medium | 17000 | 0.040 s | 52.4 MiB | 428422 |
| symfony/http-kernel | php | medium | medium | 11930 | 0.032 s | 33.0 MiB | 375915 |
| Las-Fuerzas-Del-Cielo/Sistema-Anti-Fraude-Electoral | php | large | large | 102997 | 0.039 s | 63.3 MiB | 2653015 |
| phpstan/phpstan | php | small | small | 2563 | 0.021 s | 23.4 MiB | 120464 |
| fightbulc/moment.php | php | small | small | 3033 | 0.010 s | 14.3 MiB | 301151 |
| digininja/DVWA | php | small | small | 8614 | 0.014 s | 21.2 MiB | 622114 |
| tedious/Stash | php | small | small | 2406 | 0.010 s | 14.0 MiB | 236445 |
| PHPOffice/PhpSpreadsheet | php | large | large | 106653 | 0.188 s | 177.9 MiB | 566890 |
| phpmyadmin/phpmyadmin | php | large | large | 96506 | 0.136 s | 129.3 MiB | 710761 |
| pdepend/pdepend | php | medium | medium | 19580 | 0.087 s | 68.3 MiB | 224376 |
| vrana/adminer | php | medium | medium | 38034 | 0.038 s | 44.8 MiB | 999834 |
| thephpleague/flysystem | php | medium | medium | 10123 | 0.017 s | 21.6 MiB | 602772 |
| PHP-CS-Fixer/PHP-CS-Fixer | php | large | large | 63682 | 0.171 s | 212.6 MiB | 372047 |
| web-token/jwt-framework | php | medium | medium | 28687 | 0.056 s | 55.4 MiB | 510872 |
| filp/whoops | php | small | small | 2157 | 0.012 s | 16.7 MiB | 179526 |
| symfony/polyfill-mbstring | php | small | small | 4626 | 0.009 s | 13.2 MiB | 514419 |
| CodepadME/laravel-tricks | php | small | small | 3615 | 0.039 s | 32.8 MiB | 92878 |
| wallabag/wallabag | php | medium | medium | 20514 | 0.044 s | 53.2 MiB | 461644 |
| predis/predis | php | medium | medium | 22594 | 0.088 s | 75.6 MiB | 256633 |
| mlazarov/supervisord-monitor | php | medium | medium | 24568 | 0.072 s | 33.9 MiB | 342690 |
| spatie/laravel-permission | php | small | small | 2608 | 0.018 s | 26.0 MiB | 146910 |
| pgrimaud/instagram-user-feed | php | small | small | 6126 | 0.014 s | 16.3 MiB | 448713 |
| HaschekSolutions/pictshare | php | small | small | 4669 | 0.099 s | 31.7 MiB | 47021 |
| SpartnerNL/Laravel-Excel | php | small | small | 7326 | 0.024 s | 21.9 MiB | 308511 |
| phparkitect/arkitect | php | small | small | 4848 | 0.021 s | 19.5 MiB | 233784 |
| ramsey/uuid | php | small | small | 4424 | 0.022 s | 22.8 MiB | 204018 |
| typecho/typecho | php | medium | medium | 23232 | 0.120 s | 57.8 MiB | 193752 |
| atymic/twitter | php | small | small | 2533 | 0.011 s | 13.0 MiB | 238373 |
| aureuserp/aureuserp | php | large | large | 429338 | 2.991 s | 548.0 MiB | 143541 |
| phacility/phabricator | php | large | large | 482175 | 0.531 s | 318.3 MiB | 907226 |
| PHPOffice/PHPWord | php | medium | medium | 27074 | 0.084 s | 47.3 MiB | 323889 |
| AdvancedCustomFields/acf | php | medium | medium | 35689 | 0.157 s | 134.7 MiB | 227960 |
| Leantime/leantime | php | large | large | 79468 | 0.316 s | 173.5 MiB | 251679 |
| pestphp/pest | php | medium | medium | 21066 | 0.032 s | 39.7 MiB | 667180 |
| WINBIGFOX/TimeScribe | php | medium | medium | 15695 | 0.025 s | 28.5 MiB | 618875 |
| investbrainapp/investbrain | php | medium | medium | 11589 | 1.081 s | 165.4 MiB | 10725 |
| dompdf/dompdf | php | medium | medium | 22191 | 0.018 s | 26.7 MiB | 1207780 |
| octobercms/october | php | large | large | 119795 | 15.871 s | 882.8 MiB | 7548 |
| roundcube/roundcubemail | php | large | large | 63416 | 0.370 s | 95.4 MiB | 171570 |
| libretime/libretime | php | large | large | 90706 | 4.289 s | 200.7 MiB | 21148 |
| z-song/laravel-admin | php | medium | medium | 23640 | 0.196 s | 61.8 MiB | 120800 |
| laramint/laravel-brain | php | medium | medium | 23558 | 0.731 s | 204.7 MiB | 32235 |
| nextcloud/all-in-one | php | medium | medium | 12857 | 0.017 s | 24.6 MiB | 773332 |
| open-telemetry/opentelemetry-php | php | medium | medium | 27889 | 0.072 s | 60.2 MiB | 385574 |
| anonaddy/anonaddy | php | medium | medium | 36453 | 0.039 s | 41.9 MiB | 945828 |
| vanilophp/framework | php | medium | medium | 20014 | 0.039 s | 37.8 MiB | 518813 |
| Codeception/Codeception | php | medium | medium | 15208 | 0.029 s | 27.8 MiB | 521413 |
| webonyx/graphql-php | php | medium | medium | 21389 | 0.049 s | 39.0 MiB | 436901 |
| flutter/flutter | dart | large | large | 807242 | 1.862 s | 1251.3 MiB | 433508 |
| firebase/flutterfire | dart | large | large | 64761 | 0.160 s | 104.9 MiB | 403657 |
| AppFlowy-IO/AppFlowy | dart | large | large | 229243 | 0.270 s | 219.0 MiB | 849357 |
| ABausG/home_widget | dart | medium | medium | 31117 | 0.056 s | 49.6 MiB | 552741 |
| chen08209/FlClash | dart | large | large | 135119 | 0.233 s | 225.7 MiB | 579672 |
| lollipopkit/flutter_server_box | dart | large | large | 246268 | 0.988 s | 611.0 MiB | 249341 |
| namanshergill/diohub | dart | large | large | 57772 | 0.041 s | 51.6 MiB | 1405186 |
| brianegan/flutter_architecture_samples | dart | medium | medium | 12616 | 0.040 s | 28.2 MiB | 316806 |
| Predidit/Kazumi | dart | large | large | 65967 | 0.034 s | 39.3 MiB | 1930996 |
| simplezhli/flutter_deer | dart | medium | medium | 16839 | 0.026 s | 20.5 MiB | 651988 |
| Davies-K/Taskez | dart | small | small | 8239 | 0.012 s | 15.3 MiB | 674432 |
| Sle2p/AniCh | dart | medium | medium | 27488 | 0.033 s | 36.9 MiB | 826677 |
| OpenStrap/edge | dart | large | large | 153065 | 0.191 s | 246.5 MiB | 803454 |
| ComicSparks/pikapika | dart | medium | medium | 31946 | 0.062 s | 41.7 MiB | 515803 |
| alibaba/flutter-go | dart | medium | medium | 26521 | 0.025 s | 29.2 MiB | 1077112 |
| nightmare-space/any_share | dart | small | small | 9122 | 0.014 s | 18.7 MiB | 652934 |
| ImranR98/Obtainium | dart | medium | medium | 33892 | 0.029 s | 40.2 MiB | 1176615 |
| alibaba/fish-redux | dart | small | small | 4484 | 0.016 s | 19.8 MiB | 275407 |
| yako-dev/flutter-settings-ui | dart | medium | medium | 16908 | 0.020 s | 24.0 MiB | 863024 |
| getlantern/lantern | dart | medium | medium | 46251 | 0.066 s | 72.6 MiB | 698994 |
| sunarya-thito/shadcn_flutter | dart | large | large | 132538 | 0.100 s | 107.1 MiB | 1320919 |
| xiaoyaocz/dart_simple_live | dart | medium | medium | 39907 | 0.060 s | 39.9 MiB | 662331 |
| UnboundTechCo/defyxVPN | dart | medium | medium | 21628 | 0.022 s | 28.5 MiB | 981667 |
| bagisto/opensource-ecommerce-mobile-app | dart | large | large | 71308 | 0.049 s | 50.5 MiB | 1452204 |
| dart-lang/pub-dev | dart | large | large | 66434 | 0.123 s | 94.8 MiB | 538131 |
| CarGuo/gsy_github_app_flutter | dart | medium | medium | 36339 | 0.040 s | 42.7 MiB | 913379 |
| wanghongenpin/proxypin | dart | large | large | 67319 | 0.053 s | 71.8 MiB | 1275461 |
| 2d-inc/HistoryOfEverything | dart | small | small | 4833 | 0.012 s | 14.5 MiB | 416863 |
| Notsfsssf/pixez-flutter | dart | large | large | 62354 | 0.131 s | 132.0 MiB | 476589 |
| cfug/dio | dart | small | small | 7698 | 0.021 s | 23.4 MiB | 365633 |
| samarthagarwal/FlutterScreens | dart | small | small | 3362 | 0.009 s | 13.3 MiB | 376287 |
| ubuntu/app-center | dart | medium | medium | 19309 | 0.029 s | 35.2 MiB | 664679 |
| felangel/bloc | dart | medium | medium | 11606 | 0.044 s | 42.0 MiB | 261579 |
| Canardoux/flutter_sound | dart | small | small | 6988 | 0.017 s | 30.5 MiB | 412477 |
| flutterchina/flukit | dart | small | small | 4586 | 0.009 s | 14.0 MiB | 487656 |
| jonataslaw/getx | dart | medium | medium | 15922 | 0.021 s | 25.7 MiB | 745240 |
| jiangtian616/JHenTai | dart | large | large | 56631 | 0.089 s | 62.3 MiB | 635813 |
| flame-engine/flame | dart | large | large | 102657 | 0.132 s | 126.1 MiB | 776270 |
| miru-project/miru-app | dart | medium | medium | 19261 | 0.050 s | 34.8 MiB | 388352 |
| KaringX/clashmi | dart | medium | medium | 35882 | 1.549 s | 197.1 MiB | 23162 |
| Sky24n/flutter_wanandroid | dart | small | small | 7314 | 0.013 s | 17.8 MiB | 578420 |
| StacDev/stac | dart | medium | medium | 46713 | 0.072 s | 67.1 MiB | 652407 |
| ComicSparks/jasmine | dart | medium | medium | 19537 | 0.021 s | 25.4 MiB | 944166 |
| mirarr-app/network-checker | dart | medium | medium | 47487 | 0.033 s | 38.1 MiB | 1460597 |
| btwld/fvm | dart | small | small | 9465 | 0.026 s | 30.9 MiB | 367907 |
| RivaanRanawat/instagram-flutter-clone | dart | small | small | 2253 | 0.009 s | 11.7 MiB | 254362 |
| liuchuancong/pure_live_TV | dart | large | large | 101277 | 0.209 s | 142.2 MiB | 484705 |
| 4seer/openflutterecommerceapp | dart | medium | medium | 14298 | 0.019 s | 19.7 MiB | 752229 |
| jesusrp98/spacex-go | dart | small | small | 6157 | 0.014 s | 16.0 MiB | 425175 |
| rrousselGit/provider | dart | small | small | 4209 | 0.025 s | 21.8 MiB | 170396 |
| appshubcc/Bettbox | dart | large | large | 116100 | 0.260 s | 263.5 MiB | 446153 |
| appditto/natrium_wallet_flutter | dart | medium | medium | 26770 | 0.030 s | 41.4 MiB | 892888 |
| Regncreative/PulseDiagnostics | dart | medium | medium | 41735 | 0.039 s | 44.3 MiB | 1072158 |
| echo-loop/Echo-Loop | dart | large | large | 182413 | 0.354 s | 227.3 MiB | 515635 |
| pawlik92/flutter_whirlpool | dart | small | small | 2303 | 0.007 s | 12.1 MiB | 310437 |
| bepass-org/oblivion | dart | medium | medium | 12297 | 0.024 s | 32.7 MiB | 507535 |
| Tencent/mxflutter | dart | large | large | 86909 | 0.379 s | 84.5 MiB | 229591 |
| harmonoid/harmonoid | dart | medium | medium | 25140 | 0.033 s | 36.6 MiB | 770626 |
| ionicfirebaseapp/getwidget | dart | medium | medium | 11792 | 0.020 s | 24.8 MiB | 598838 |
| aaronoe/FlutterCinematic | dart | small | small | 2000 | 0.009 s | 11.6 MiB | 234553 |
| Chevey339/kelivo | dart | large | large | 660589 | 5.122 s | 730.0 MiB | 128970 |
| hacktons/convex_bottom_bar | dart | small | small | 2492 | 0.009 s | 12.3 MiB | 270866 |
| sdegenaar/liquid_glass_widgets | dart | large | large | 96131 | 0.105 s | 117.0 MiB | 913875 |
| mhmzdev/the-holy-quran-app | dart | small | small | 4017 | 0.014 s | 16.0 MiB | 277401 |
| hamaluik/timecop | dart | small | small | 8733 | 0.015 s | 18.5 MiB | 588814 |
| gskinnerTeam/flutter-wonderous-app | dart | medium | medium | 23407 | 0.020 s | 28.7 MiB | 1141854 |
| bp74/StageXL | dart | medium | medium | 17524 | 0.020 s | 23.7 MiB | 879334 |
| gokadzev/Musify | dart | medium | medium | 39949 | 0.036 s | 40.3 MiB | 1117901 |
| mirarr-app/mirarr | dart | medium | medium | 28302 | 0.027 s | 31.2 MiB | 1039827 |
| guilherme-v/flutter-clean-architecture-example | dart | small | small | 3020 | 0.012 s | 13.9 MiB | 261959 |
| GitJournal/GitJournal | dart | medium | medium | 28316 | 0.056 s | 50.0 MiB | 509290 |
| YuanDevTeam/OneXray | dart | large | large | 67241 | 0.081 s | 101.7 MiB | 825099 |
| sass/dart-sass | dart | medium | medium | 40673 | 0.068 s | 74.7 MiB | 602262 |
| avdept/JellyBoxPlayer | dart | large | large | 86644 | 0.095 s | 109.2 MiB | 913694 |
| TheAlphamerc/flutter_twitter_clone | dart | medium | medium | 13582 | 0.013 s | 17.9 MiB | 1022529 |
| ryanheise/audio_service | dart | small | small | 5891 | 0.019 s | 16.7 MiB | 309196 |
| bostrot/wslmanager | dart | large | large | 56761 | 0.060 s | 72.8 MiB | 947243 |
| xuelongqy/flutter_easy_refresh | dart | medium | medium | 17664 | 0.028 s | 30.1 MiB | 624710 |
| Sky24n/GreenTravel | dart | small | small | 2339 | 0.009 s | 12.7 MiB | 249370 |
| isar/isar | dart | medium | medium | 10399 | 0.045 s | 43.9 MiB | 233570 |
| dart-lang/build | dart | medium | medium | 40435 | 0.121 s | 96.9 MiB | 334658 |
| akaMrNagar/Mindful | dart | large | large | 50358 | 0.065 s | 50.9 MiB | 780064 |
| gskinnerTeam/flutter-folio | dart | medium | medium | 11083 | 0.016 s | 18.2 MiB | 675746 |
| tekartik/sembast.dart | dart | medium | medium | 11395 | 0.023 s | 31.2 MiB | 504316 |
| pichillilorenzo/flutter_inappwebview | dart | large | large | 109308 | 0.206 s | 157.3 MiB | 531411 |
| cddqssc/Caption-Trans | dart | small | small | 8250 | 0.020 s | 17.1 MiB | 410535 |
| HTWMedia/HTV | dart | small | small | 5686 | 0.012 s | 15.1 MiB | 467258 |
| roughike/inKino | dart | small | small | 5042 | 0.018 s | 15.5 MiB | 279396 |
| Tarikul711/flutter-ecommerce | dart | small | small | 2290 | 0.009 s | 12.6 MiB | 255816 |
| best-flutter/flutter_swiper | dart | small | small | 2653 | 0.010 s | 12.9 MiB | 267314 |
| Tkko/Flutter_Pinput | dart | small | small | 3634 | 0.014 s | 17.1 MiB | 262378 |
| GhostenEditor/Ghosten-Player | dart | medium | medium | 31040 | 0.025 s | 33.2 MiB | 1238261 |
| ReactiveX/rxdart | dart | small | small | 6582 | 0.027 s | 29.0 MiB | 242916 |
| kangpeiqin/bilivideo_down | dart | small | small | 2947 | 0.008 s | 12.2 MiB | 379355 |
| Hyper-Beast/BiliTV | dart | medium | medium | 17090 | 0.015 s | 20.5 MiB | 1146890 |
| GimelStudio/GimelStudio | dart | small | small | 8142 | 0.018 s | 17.0 MiB | 459879 |
| memex-lab/memex | dart | large | large | 132941 | 0.109 s | 128.1 MiB | 1222368 |
| simolus3/drift | dart | large | large | 93152 | 0.171 s | 139.7 MiB | 544940 |
| iebb/mithka | dart | large | large | 301912 | 0.180 s | 204.6 MiB | 1674001 |
| breeze-project-org/Breeze | dart | large | large | 84508 | 0.173 s | 140.5 MiB | 487983 |
| open-mmlab/mmsegmentation | python | large | large | 62867 | 0.046 s | 61.1 MiB | 1373557 |
| google-deepmind/sonnet | python | small | small | 9251 | 0.016 s | 23.8 MiB | 566829 |
| ruotianluo/self-critical.pytorch | python | small | small | 6130 | 0.097 s | 24.3 MiB | 63001 |
| huggingface/accelerate | python | medium | medium | 34480 | 0.027 s | 43.4 MiB | 1258295 |
| Ekultek/Zeus-Scanner | python | small | small | 5714 | 0.009 s | 14.9 MiB | 631050 |
| awslabs/mcp | python | large | large | 272427 | 0.389 s | 380.5 MiB | 700127 |
| baidu/DDParser | python | small | small | 8689 | 0.012 s | 18.8 MiB | 708391 |
| yt-dlp/yt-dlp | python | large | large | 201346 | 0.078 s | 134.1 MiB | 2592457 |
| anthropics/skills | python | medium | medium | 17061 | 0.020 s | 32.0 MiB | 853751 |
| scofield7419/Video-of-Thought | python | small | small | 7538 | 0.011 s | 19.8 MiB | 661052 |
| microsoft/markitdown | python | small | small | 7117 | 0.012 s | 18.5 MiB | 575057 |
| keras-team/keras-hub | python | large | large | 213794 | 0.107 s | 157.8 MiB | 1992631 |
| boto/boto3 | python | small | small | 6820 | 0.015 s | 20.5 MiB | 455721 |
| MichalGeyer/plug-and-play | python | small | small | 8194 | 0.011 s | 19.7 MiB | 715404 |
| paramiko/paramiko | python | medium | medium | 15278 | 0.014 s | 19.0 MiB | 1119890 |
| AUTOMATIC1111/stable-diffusion-webui | python | medium | medium | 33074 | 0.031 s | 46.5 MiB | 1069059 |
| dflook/terraform-github-actions | python | small | small | 6828 | 0.013 s | 17.5 MiB | 515504 |
| nextlevelbuilder/ui-ux-pro-max-skill | python | medium | medium | 24510 | 0.124 s | 64.5 MiB | 198297 |
| simpleai-team/simpleai | python | small | small | 3118 | 0.050 s | 25.1 MiB | 62664 |
| Graphify-Labs/graphify | python | large | large | 91932 | 0.114 s | 162.7 MiB | 808268 |
| github/spec-kit | python | large | large | 75095 | 0.128 s | 151.2 MiB | 586064 |
| darknessomi/musicbox | python | small | small | 6772 | 0.010 s | 16.2 MiB | 676619 |
| otto-torino/django-baton | python | small | small | 3093 | 0.452 s | 42.5 MiB | 6846 |
| langchain-ai/langchain | python | large | large | 205996 | 0.155 s | 184.7 MiB | 1328675 |
| piglei/ai-vocabulary-builder | python | small | small | 2172 | 0.011 s | 14.7 MiB | 205057 |
| Comfy-Org/ComfyUI | python | large | large | 256581 | 0.152 s | 248.2 MiB | 1688192 |
| pymc-devs/pymc | python | large | large | 51954 | 0.040 s | 63.8 MiB | 1312905 |
| ADLab-AutoDrive/BEVFusion | python | large | large | 109345 | 0.076 s | 101.2 MiB | 1444470 |
| HKUDS/AutoAgent | python | medium | medium | 13675 | 0.016 s | 24.0 MiB | 882180 |
| sehmaschine/django-filebrowser | python | small | small | 2586 | 0.010 s | 15.4 MiB | 261279 |
| ytdl-org/youtube-dl | python | large | large | 137578 | 0.059 s | 86.6 MiB | 2327171 |
| falconry/falcon | python | medium | medium | 26799 | 0.024 s | 35.2 MiB | 1133300 |
| browser-use/browser-use | python | medium | medium | 14734 | 0.020 s | 35.3 MiB | 739122 |
| tobymao/sqlglot | python | large | large | 72710 | 0.113 s | 137.5 MiB | 641689 |
| JesusFreke/lalboard | python | small | small | 4108 | 0.014 s | 13.5 MiB | 297814 |
| concept-graphs/concept-graphs | python | small | small | 8183 | 0.010 s | 16.1 MiB | 803640 |
| jiaaro/pydub | python | small | small | 2555 | 0.008 s | 12.6 MiB | 309633 |
| Panniantong/Agent-Reach | python | small | small | 8000 | 0.016 s | 22.0 MiB | 499546 |
| poljar/weechat-matrix | python | small | small | 8270 | 0.011 s | 15.4 MiB | 771356 |
| openai/whisper | python | small | small | 3257 | 0.007 s | 12.5 MiB | 435824 |
| harlanhong/CVPR2022-DaGAN | python | small | small | 6376 | 0.012 s | 18.3 MiB | 547486 |
| D4Vinci/Scrapling | python | medium | medium | 14643 | 0.022 s | 35.6 MiB | 656950 |
| Jakeschincariol/day-trader-skill | python | small | small | 7520 | 0.014 s | 19.8 MiB | 545120 |
| fastapi/fastapi | python | medium | medium | 31370 | 0.074 s | 91.7 MiB | 424578 |
| meituan-longcat/LongCat-Video | python | medium | medium | 10988 | 0.013 s | 20.7 MiB | 872941 |
| gcovr/gcovr | python | medium | medium | 15485 | 0.133 s | 229.4 MiB | 116759 |
| py2exe/py2exe | python | small | small | 3360 | 0.011 s | 12.4 MiB | 293197 |
| dataabc/weiboSpider | python | small | small | 2038 | 0.007 s | 11.4 MiB | 272527 |
| 51bitquant/binance_grid_trader | python | small | small | 6135 | 0.009 s | 15.0 MiB | 667637 |
| nvbn/thefuck | python | small | small | 5066 | 0.015 s | 18.9 MiB | 339930 |
| lovit/soynlp | python | small | small | 5991 | 0.010 s | 15.1 MiB | 624458 |
| xonsh/xonsh | python | large | large | 56432 | 0.122 s | 78.3 MiB | 461253 |
| 3b1b/manim | python | medium | medium | 21968 | 0.015 s | 22.5 MiB | 1438748 |
| odysseus-dev/odysseus | python | large | large | 244931 | 2.104 s | 642.4 MiB | 116432 |
| domlysz/BlenderGIS | python | medium | medium | 27046 | 0.016 s | 28.0 MiB | 1653258 |
| VoltaML/voltaML-fast-stable-diffusion | python | medium | medium | 24640 | 0.068 s | 95.9 MiB | 362491 |
| taehoonlee/tensornets | python | medium | medium | 12161 | 0.012 s | 22.2 MiB | 998847 |
| aliyun/aliyun-oss-python-sdk | python | medium | medium | 14582 | 0.020 s | 28.0 MiB | 723009 |
| unclecode/crawl4ai | python | large | large | 67679 | 0.066 s | 86.5 MiB | 1031439 |
| 666ghj/MiroFish | python | medium | medium | 21160 | 0.020 s | 29.5 MiB | 1047250 |
| kartograph/kartograph.py | python | small | small | 3909 | 0.008 s | 13.3 MiB | 510299 |
| PeterL1n/RobustVideoMatting | python | small | small | 2784 | 0.008 s | 13.4 MiB | 359843 |
| fportantier/habu | python | small | small | 5945 | 0.010 s | 15.4 MiB | 605325 |
| platformio/platformio-core | python | medium | medium | 22152 | 0.017 s | 22.7 MiB | 1292425 |
| superdesigndev/treg | python | large | large | 133225 | 0.173 s | 228.7 MiB | 770050 |
| pwr-Solaar/Solaar | python | medium | medium | 31887 | 0.026 s | 39.1 MiB | 1227046 |
| kennbroorg/iKy | python | medium | medium | 13801 | 0.019 s | 29.0 MiB | 733113 |
| abi/screenshot-to-code | python | medium | medium | 11777 | 0.022 s | 30.8 MiB | 528596 |
| conan-io/conan | python | large | large | 51375 | 0.053 s | 71.9 MiB | 968537 |
| runesleo/x-reader | python | medium | medium | 11368 | 0.020 s | 21.2 MiB | 565625 |
| OpenBMB/VisRAG | python | large | large | 87412 | 0.059 s | 90.8 MiB | 1469288 |
| autonomousvision/stylegan-xl | python | medium | medium | 12009 | 0.012 s | 20.2 MiB | 994658 |
| usestrix/strix | python | medium | medium | 39946 | 0.382 s | 101.5 MiB | 104493 |
| RecursiveMAS/RecursiveMAS | python | medium | medium | 14723 | 0.015 s | 23.8 MiB | 962259 |
| saulpw/visidata | python | medium | medium | 33135 | 0.026 s | 38.1 MiB | 1271692 |
| hiyouga/LlamaFactory | python | medium | medium | 42248 | 0.037 s | 48.6 MiB | 1145925 |
| tensorflow/transform | python | medium | medium | 23648 | 0.024 s | 36.0 MiB | 967287 |
| ScottSloan/Bili23-Downloader | python | large | large | 53373 | 0.021 s | 29.9 MiB | 2542076 |
| oumi-ai/oumi | python | large | large | 79380 | 0.069 s | 88.6 MiB | 1142362 |
| cv-cat/XHS_ALL_IN_ONE | python | medium | medium | 17832 | 0.033 s | 37.2 MiB | 542304 |
| Alishahryar1/free-claude-code | python | large | large | 79409 | 0.103 s | 158.8 MiB | 768978 |
| asgeirtj/system_prompts_leaks | python | medium | medium | 32579 | 0.061 s | 51.1 MiB | 533114 |
| angr/angr | python | large | large | 278534 | 0.294 s | 303.3 MiB | 947755 |
| binary-husky/gpt_academic | python | medium | medium | 49008 | 0.144 s | 63.1 MiB | 339313 |
| spyder-ide/spyder | python | large | large | 160228 | 2.157 s | 839.9 MiB | 74298 |
| ansible/ansible | python | large | large | 105271 | 0.126 s | 111.2 MiB | 834297 |
| tox-dev/filelock | python | medium | medium | 14098 | 0.025 s | 35.2 MiB | 569740 |
| FoundationAgents/MetaGPT | python | large | large | 54195 | 0.038 s | 50.9 MiB | 1443570 |
| mem0ai/mem0 | python | large | large | 66570 | 0.109 s | 123.4 MiB | 611948 |
| HypothesisWorks/hypothesis | python | medium | medium | 37505 | 0.037 s | 64.5 MiB | 1007592 |
| Kuaishou-OneRec/OpenOneRec | python | large | large | 141326 | 0.163 s | 214.7 MiB | 867596 |
| scikit-hep/awkward | python | large | large | 101342 | 0.200 s | 240.0 MiB | 507767 |
| MemPalace/mempalace | python | large | large | 84308 | 0.094 s | 123.8 MiB | 897907 |
| kivy/python-for-android | python | medium | medium | 14924 | 0.019 s | 23.8 MiB | 788998 |
| exo-explore/exo | python | large | large | 53116 | 0.070 s | 82.2 MiB | 754891 |
| ashawkey/stable-dreamfusion | python | medium | medium | 16497 | 0.025 s | 29.2 MiB | 653938 |
| fal-ai/fal | python | medium | medium | 37140 | 0.029 s | 38.0 MiB | 1285023 |
| wshobson/agents | python | medium | medium | 10398 | 0.037 s | 24.9 MiB | 277850 |
| apple-aiml-research/ml-ferret | python | medium | medium | 12013 | 0.020 s | 29.1 MiB | 607695 |
| LAION-AI/Open-Assistant | python | medium | medium | 36814 | 0.045 s | 53.9 MiB | 819458 |
| miniflux/v2 | go | medium | medium | 36633 | 0.050 s | 67.1 MiB | 734593 |
| NyaaPantsu/nyaa | go | medium | medium | 12014 | 0.165 s | 50.7 MiB | 72618 |
| ollama/ollama | go | large | large | 150969 | 0.199 s | 264.7 MiB | 757583 |
| anchore/syft | go | large | large | 73875 | 0.126 s | 142.2 MiB | 586525 |
| michaelsauter/crane | go | small | small | 3591 | 0.011 s | 14.6 MiB | 320247 |
| lib/pq | go | small | small | 7596 | 0.014 s | 22.9 MiB | 534094 |
| piotrnar/gocoin | go | large | large | 52453 | 0.231 s | 190.6 MiB | 227128 |
| ThreeDotsLabs/watermill | go | medium | medium | 14471 | 0.026 s | 32.8 MiB | 559139 |
| JuliusBrussee/caveman | go | large | large | 86647 | 0.165 s | 232.5 MiB | 524767 |
| gruntwork-io/terragrunt | go | large | large | 127399 | 0.254 s | 287.3 MiB | 501390 |
| faceair/clash-speedtest | go | small | small | 2703 | 0.008 s | 13.6 MiB | 328579 |
| google/go-cloud | go | medium | medium | 32581 | 0.045 s | 51.6 MiB | 727808 |
| safebucket/safebucket | go | medium | medium | 21214 | 0.048 s | 51.8 MiB | 445203 |
| fatedier/frp | go | medium | medium | 35256 | 0.034 s | 52.9 MiB | 1024313 |
| gorse-io/gorse | go | medium | medium | 29787 | 0.046 s | 59.0 MiB | 648516 |
| samber/oops | go | small | small | 2233 | 0.068 s | 14.3 MiB | 32659 |
| syncthing/syncthing | go | large | large | 52846 | 0.074 s | 103.6 MiB | 714486 |
| etcd-io/bbolt | go | small | small | 8020 | 0.022 s | 27.2 MiB | 363279 |
| aarzilli/nucular | go | medium | medium | 15257 | 0.015 s | 24.3 MiB | 1011313 |
| gohugoio/hugo | go | large | large | 92681 | 0.402 s | 121.5 MiB | 230816 |
| SpecterOps/AzureHound | go | medium | medium | 16036 | 0.028 s | 30.3 MiB | 565480 |
| gin-gonic/gin | go | small | small | 5364 | 0.017 s | 26.4 MiB | 312728 |
| gomodule/redigo | go | small | small | 2840 | 0.009 s | 15.2 MiB | 320003 |
| junegunn/fzf | go | medium | medium | 22956 | 0.024 s | 31.4 MiB | 956186 |
| tmc/langchaingo | go | medium | medium | 44487 | 0.084 s | 80.2 MiB | 529318 |
| reviewdog/reviewdog | go | small | small | 8072 | 0.122 s | 23.6 MiB | 66260 |
| element-hq/dendrite | go | large | large | 86596 | 0.142 s | 103.0 MiB | 611138 |
| netdata/netdata | go | large | large | 448018 | 1.117 s | 860.9 MiB | 401211 |
| tidwall/tile38 | go | medium | medium | 22106 | 0.073 s | 30.9 MiB | 303932 |
| caddyserver/caddy | go | large | large | 50918 | 0.108 s | 84.8 MiB | 470296 |
| cloudnative-pg/cloudnative-pg | go | large | large | 73516 | 0.149 s | 140.8 MiB | 494500 |
| failsafe-security/artex | go | large | large | 53230 | 0.100 s | 111.8 MiB | 530796 |
| nektos/act | go | medium | medium | 15602 | 0.028 s | 35.5 MiB | 549702 |
| real-web-world/hh-lol-prophet | go | small | small | 3995 | 0.011 s | 12.3 MiB | 361395 |
| prometheus/prometheus | go | large | large | 120405 | 0.509 s | 277.9 MiB | 236385 |
| gokcehan/lf | go | medium | medium | 10456 | 0.020 s | 20.7 MiB | 531785 |
| gotomicro/ego | go | medium | medium | 11757 | 0.071 s | 25.9 MiB | 164713 |
| traefik/traefik | go | large | large | 56672 | 0.359 s | 245.1 MiB | 158029 |
| goksan/statusnook | go | medium | medium | 17108 | 0.028 s | 26.7 MiB | 620165 |
| usememos/memos | go | medium | medium | 47702 | 0.213 s | 182.0 MiB | 223598 |
| flannel-io/flannel | go | medium | medium | 10364 | 0.022 s | 21.7 MiB | 474954 |
| v2fly/geoip | go | small | small | 2468 | 0.011 s | 12.6 MiB | 231026 |
| rclone/rclone | go | large | large | 199125 | 0.385 s | 213.2 MiB | 517537 |
| sosedoff/pgweb | go | small | small | 3504 | 0.669 s | 48.8 MiB | 5237 |
| qifengzhang007/GinSkeleton | go | small | small | 4914 | 0.032 s | 25.8 MiB | 153093 |
| router-for-me/CLIProxyAPI | go | large | large | 332082 | 0.990 s | 732.5 MiB | 335368 |
| go-gitea/gitea | go | large | large | 262121 | 0.443 s | 331.6 MiB | 591599 |
| hybridgroup/gobot | go | large | large | 54354 | 0.097 s | 68.8 MiB | 562002 |
| multica-ai/multica | go | large | large | 290550 | 0.890 s | 943.0 MiB | 326565 |
| alibaba/open-code-review | go | medium | medium | 37725 | 0.128 s | 141.5 MiB | 294712 |
| goplus/xgo | go | medium | medium | 37665 | 0.060 s | 47.5 MiB | 631630 |
| netxfly/sec-dev-in-action-src | go | medium | medium | 13151 | 1.185 s | 187.9 MiB | 11098 |
| wagoodman/dive | go | small | small | 8289 | 0.014 s | 22.2 MiB | 580376 |
| certimate-go/certimate | go | large | large | 88718 | 0.248 s | 145.4 MiB | 357307 |
| etcd-io/etcd | go | large | large | 76188 | 0.103 s | 133.9 MiB | 737457 |
| QuantumNous/new-api | go | large | large | 162009 | 0.270 s | 314.0 MiB | 600587 |
| ethereum/go-ethereum | go | large | large | 184759 | 3.544 s | 303.9 MiB | 52136 |
| kubernetes-sigs/kubebuilder | go | medium | medium | 34794 | 0.064 s | 82.4 MiB | 540725 |
| prometheus/statsd_exporter | go | small | small | 2987 | 0.012 s | 18.3 MiB | 241492 |
| MHSanaei/3x-ui | go | large | large | 96257 | 0.174 s | 237.8 MiB | 551875 |
| runatlantis/atlantis | go | medium | medium | 37686 | 0.403 s | 132.8 MiB | 93490 |
| mudler/LocalRecall | go | small | small | 7873 | 0.017 s | 25.0 MiB | 462068 |
| bitnami/sealed-secrets | go | small | small | 2947 | 0.015 s | 20.4 MiB | 196462 |
| AlistGo/alist | go | large | large | 100905 | 0.069 s | 96.2 MiB | 1455749 |
| google/pprof | go | medium | medium | 12913 | 0.020 s | 30.8 MiB | 657621 |
| sijms/go-ora | go | large | large | 242193 | 0.970 s | 1559.8 MiB | 249718 |
| hashicorp/terraform | go | large | large | 182287 | 0.470 s | 423.9 MiB | 387537 |
| gtsteffaniak/filebrowser | go | large | large | 72016 | 5.396 s | 204.0 MiB | 13346 |
| bqlpfy/flux-panel | go | large | large | 52230 | 0.054 s | 70.8 MiB | 958861 |
| gogs/gogs | go | large | large | 60526 | 0.147 s | 147.7 MiB | 412289 |
| quexten/goldwarden | go | small | small | 8899 | 0.013 s | 19.2 MiB | 691735 |
| v2ray/v2ray-core | go | medium | medium | 30798 | 0.053 s | 72.1 MiB | 577743 |
| mark3labs/mcp-go | go | medium | medium | 26116 | 0.051 s | 84.5 MiB | 507254 |
| twpayne/go-geom | go | small | small | 7119 | 0.017 s | 22.7 MiB | 423843 |
| mvdan/sh | go | medium | medium | 19616 | 0.025 s | 36.5 MiB | 789192 |
| charmbracelet/bubbletea | go | small | small | 9634 | 0.013 s | 17.6 MiB | 760744 |
| spf13/cobra | go | small | small | 5165 | 0.014 s | 19.4 MiB | 381344 |
| hashicorp/raft | go | small | small | 8243 | 0.018 s | 22.3 MiB | 470103 |
| rcrowley/go-tigertonic | go | small | small | 2117 | 0.009 s | 14.5 MiB | 229924 |
| danielmiessler/Fabric | go | medium | medium | 21384 | 0.036 s | 42.5 MiB | 601899 |
| kubernetes-sigs/external-dns | go | medium | medium | 29680 | 0.071 s | 112.9 MiB | 419118 |
| redcode-labs/Coldfire | go | small | small | 2059 | 0.008 s | 11.3 MiB | 261050 |
| yliu7949/KouShare-dl | go | small | small | 3562 | 0.011 s | 13.2 MiB | 316710 |
| smallstep/certificates | go | medium | medium | 39381 | 0.095 s | 128.6 MiB | 414948 |
| schollz/croc | go | medium | medium | 28555 | 0.038 s | 55.9 MiB | 755492 |
| dinedal/textql | go | small | small | 4194 | 0.009 s | 13.8 MiB | 487207 |
| onsi/ginkgo | go | medium | medium | 18114 | 0.034 s | 51.7 MiB | 535813 |
| itzg/mc-router | go | small | small | 6165 | 0.012 s | 18.5 MiB | 531943 |
| charmbracelet/bubbles | go | small | small | 7333 | 0.015 s | 18.6 MiB | 488336 |
| vishen/go-chromecast | go | small | small | 5089 | 0.012 s | 15.9 MiB | 420939 |
| teamhanko/hanko | go | medium | medium | 31304 | 0.050 s | 60.3 MiB | 630878 |
| zombiezen/go-sqlite | go | small | small | 6623 | 0.012 s | 17.8 MiB | 549218 |
| gofiber/fiber | go | medium | medium | 40395 | 0.069 s | 97.6 MiB | 586979 |
| evilmartians/lefthook | go | small | small | 7957 | 0.019 s | 23.2 MiB | 421229 |
| go-gorm/gorm | go | medium | medium | 12497 | 0.029 s | 41.6 MiB | 435908 |
| google/badwolf | go | medium | medium | 12683 | 0.023 s | 29.2 MiB | 545402 |
| securego/gosec | go | medium | medium | 37606 | 0.028 s | 43.0 MiB | 1355053 |
| HoudiniGraphql/houdini | go | medium | medium | 29044 | 0.072 s | 67.5 MiB | 400620 |
| GoAdminGroup/go-admin | go | medium | medium | 37153 | 0.298 s | 98.9 MiB | 124552 |
| docker/compose | go | medium | medium | 31304 | 0.064 s | 71.3 MiB | 491799 |
| pgmq/pgmq | sql | medium | medium | 10854 | 0.046 s | 50.6 MiB | 234837 |
| oracle-samples/db-sample-schemas | sql | large | large | 110419 | 0.150 s | 336.7 MiB | 736210 |
| BrentOzarULTD/SQL-Server-First-Responder-Kit | sql | large | large | 137263 | 0.210 s | 521.4 MiB | 654326 |
| olahallengren/sql-server-maintenance-solution | sql | medium | medium | 20808 | 0.047 s | 117.8 MiB | 438310 |
| smpetersgithub/AdvancedSQLPuzzles | sql | medium | medium | 11192 | 0.020 s | 35.4 MiB | 566574 |
| chinnonsantos/sql-paises-estados-cidades | sql | medium | medium | 18097 | 0.076 s | 204.5 MiB | 237778 |
| openmaptiles/openmaptiles | sql | medium | medium | 10411 | 0.017 s | 41.5 MiB | 595964 |
| pgpartman/pg_partman | sql | large | large | 156326 | 0.255 s | 320.6 MiB | 614139 |
| lerocha/chinook-database | sql | large | large | 173602 | 0.198 s | 762.5 MiB | 876383 |
| rin-nas/postgresql-patterns-library | sql | medium | medium | 12411 | 0.017 s | 27.9 MiB | 747951 |
| postgis/postgis | sql | medium | medium | 29736 | 0.118 s | 228.2 MiB | 250956 |
| darold/pgFormatter | sql | large | large | 310653 | 0.460 s | 550.5 MiB | 674753 |
| NikolayS/PgQue | sql | medium | medium | 34478 | 0.052 s | 75.4 MiB | 660047 |
| tanelpoder/tpt-oracle | sql | large | large | 100830 | 0.304 s | 794.0 MiB | 331624 |
| erikdarlingdata/DarlingData | sql | large | large | 145386 | 0.210 s | 405.0 MiB | 691147 |
| NixOS/hydra | sql | medium | medium | 38904 | 0.344 s | 135.7 MiB | 113105 |
| amachanic/sp_whoisactive | sql | medium | medium | 14923 | 0.025 s | 95.8 MiB | 588824 |
| microsoft/fhir-server | sql | large | large | 335344 | 0.661 s | 696.3 MiB | 506961 |
| cahyadsn/wilayah | sql | large | large | 509905 | 0.457 s | 1228.7 MiB | 1115331 |
| utPLSQL/utPLSQL | sql | small | small | 2769 | 0.015 s | 20.2 MiB | 188461 |
| NikolayS/postgres_dba | sql | small | small | 2900 | 0.012 s | 22.9 MiB | 244105 |
| trickerer/Trinity-Bots | sql | medium | medium | 28859 | 0.076 s | 214.5 MiB | 379480 |
| theory/pgtap | sql | small | small | 4990 | 0.039 s | 79.7 MiB | 128499 |
| starkfell/100DaysOfIaC | sql | small | small | 5460 | 0.025 s | 60.2 MiB | 214660 |
| aquametalabs/aquameta | sql | small | small | 4742 | 0.027 s | 28.7 MiB | 178286 |
| jOOQ/sakila | sql | large | large | 928489 | 3.038 s | 6482.5 MiB | 305627 |
| microsoft/Windows-appsample-customers-orders-database | sql | medium | medium | 16236 | 0.071 s | 82.7 MiB | 228747 |
| dbkangaroo/kangaroo | sql | large | large | 141672 | 1.085 s | 1793.3 MiB | 130579 |
| mqttsnet/thinglinks | sql | medium | medium | 11692 | 2.099 s | 501.1 MiB | 5571 |
| marcingminski/sqlwatch | sql | medium | medium | 14828 | 0.028 s | 31.0 MiB | 537275 |
| lorint/AdventureWorks-for-Postgres | sql | small | small | 2732 | 0.016 s | 30.5 MiB | 165641 |
| 3dcitydb/3dcitydb | sql | small | small | 2899 | 0.011 s | 23.5 MiB | 274239 |
| geocompass/pg-coordtransform | sql | small | small | 2117 | 0.009 s | 15.3 MiB | 234419 |
| tSQLt-org/tSQLt | sql | medium | medium | 24792 | 0.034 s | 60.2 MiB | 733937 |
| pljson/pljson | sql | small | small | 8422 | 0.019 s | 36.9 MiB | 444662 |
| andrelugomes/digital-innovation-one | sql | medium | medium | 11873 | 0.013 s | 21.3 MiB | 890734 |
| Abstrct/Schemaverse | sql | small | small | 9141 | 0.177 s | 66.9 MiB | 51505 |
| basedosdados/sdk | sql | medium | medium | 19773 | 0.046 s | 46.0 MiB | 432218 |
| pgpointcloud/pointcloud | sql | medium | medium | 40779 | 0.489 s | 1126.7 MiB | 83339 |
| pgq/pgq | sql | small | small | 3223 | 0.012 s | 21.1 MiB | 259987 |
| pgMemento/pgMemento | sql | small | small | 6727 | 0.013 s | 29.1 MiB | 500932 |
| siqichen-usc/LeetCode-SQL-Summary | sql | small | small | 4664 | 0.017 s | 22.0 MiB | 280714 |
| bnagy/cgasm | sql | large | large | 53520 | 0.025 s | 44.4 MiB | 2127810 |
| postgis/h3-pg | sql | small | small | 5558 | 0.018 s | 35.8 MiB | 303587 |
| czwbig/Tmall_JavaEE | sql | medium | medium | 29551 | 0.103 s | 248.5 MiB | 286831 |
| Hameds/IranCountryDivisions | sql | large | large | 1047837 | 1.719 s | 5614.2 MiB | 609506 |
| powa-team/pg_qualstats | sql | small | small | 3342 | 0.017 s | 25.2 MiB | 197473 |
| MontageD/nuxt-maopingshou | sql | small | small | 6565 | 0.049 s | 79.9 MiB | 135031 |
| babelfish-for-postgresql/babelfish_extensions | sql | large | large | 178071 | 0.727 s | 664.0 MiB | 245079 |
| xocolatl/periods | sql | small | small | 9680 | 0.018 s | 41.2 MiB | 552724 |
| DavidSchanzer/Sql-Server-DBA-Toolbox | sql | medium | medium | 21541 | 0.026 s | 64.6 MiB | 821323 |
| oraclebase/dba | sql | small | small | 7940 | 0.015 s | 22.5 MiB | 540844 |
| Dogkann/sql-calisma-ornekleri | sql | small | small | 9401 | 0.029 s | 60.6 MiB | 325547 |
| pgflow-dev/pgflow | sql | medium | medium | 20392 | 0.079 s | 91.8 MiB | 257105 |
| microsoft/Azure_Synapse_Toolbox | sql | small | small | 3543 | 0.011 s | 23.8 MiB | 310579 |
| supabase/splinter | sql | small | small | 4200 | 0.024 s | 38.6 MiB | 175195 |
| OHDSI/Vocabulary-v5.0 | sql | large | large | 157440 | 0.242 s | 359.3 MiB | 651463 |
| hasura/graphql-bench | sql | medium | medium | 39402 | 0.313 s | 727.4 MiB | 125790 |
| pgspider/sqlite_fdw | sql | large | large | 75081 | 0.301 s | 432.4 MiB | 249192 |
| drobcosta/digital_innovation_one | sql | small | small | 4057 | 0.057 s | 99.2 MiB | 71362 |
| vibhorkum/pg_background | sql | small | small | 6064 | 0.022 s | 30.3 MiB | 276544 |
| crtsh/certwatch_db | sql | small | small | 4476 | 0.018 s | 34.7 MiB | 243553 |
| NikolayS/pg_ash | sql | medium | medium | 22488 | 0.041 s | 70.5 MiB | 544470 |
| ether-camp/ethereum-harmony | sql | large | large | 143336 | 0.205 s | 337.1 MiB | 700661 |
| supabase-community/supabase-graphql-example | sql | small | small | 2805 | 0.015 s | 27.1 MiB | 191138 |
| wuchong/flink-sql-demo | sql | small | small | 5017 | 0.011 s | 27.4 MiB | 445377 |
| TexanInParis/Effective-SQL | sql | large | large | 110136 | 1.249 s | 2994.6 MiB | 88151 |
| pgspider/parquet_s3_fdw | sql | medium | medium | 27272 | 0.121 s | 250.4 MiB | 225283 |
| sivers/sivers | sql | small | small | 5372 | 0.046 s | 36.8 MiB | 117698 |
| jeesun/oauthserver | sql | large | large | 242903 | 1.098 s | 2598.8 MiB | 221185 |
| rrg92/sqlserver-lib | sql | small | small | 8326 | 0.015 s | 25.2 MiB | 542612 |
| cseagle/fREedom | sql | small | small | 3477 | 0.037 s | 27.5 MiB | 93872 |
| stac-utils/pgstac | sql | large | large | 235203 | 0.406 s | 316.5 MiB | 579469 |
| yudaocode/yudao-boot-mini | sql | large | large | 58668 | 0.931 s | 2967.4 MiB | 62989 |
| orbisgis/h2gis | sql | small | small | 8342 | 0.123 s | 234.5 MiB | 67792 |
| journeyapps/node-sqlcipher | sql | medium | medium | 10003 | 0.060 s | 166.0 MiB | 165858 |
| czwbig/Tmall_SSM | sql | medium | medium | 14694 | 0.168 s | 247.0 MiB | 87616 |
| deajan/osync | shell | medium | medium | 18782 | 0.023 s | 40.8 MiB | 816456 |
| ohmyzsh/ohmyzsh | shell | medium | medium | 26488 | 0.032 s | 32.2 MiB | 816515 |
| msitarzewski/agency-agents | shell | small | small | 4429 | 0.011 s | 15.9 MiB | 387588 |
| telekom-security/tpotce | shell | small | small | 3001 | 0.064 s | 19.8 MiB | 46703 |
| nvm-sh/nvm | shell | small | small | 7190 | 0.020 s | 20.6 MiB | 359252 |
| tw93/Mole | shell | large | large | 50452 | 0.058 s | 66.2 MiB | 863780 |
| frankbria/ralph-claude-code | shell | medium | medium | 10174 | 0.016 s | 21.8 MiB | 625765 |
| pi-hole/pi-hole | shell | small | small | 4867 | 0.014 s | 22.8 MiB | 354553 |
| getsentry/self-hosted | shell | small | small | 2308 | 0.010 s | 14.8 MiB | 235647 |
| romkatv/powerlevel10k | shell | medium | medium | 14978 | 0.023 s | 30.6 MiB | 650681 |
| dockur/windows | shell | medium | medium | 12602 | 0.014 s | 26.0 MiB | 915261 |
| Danilop95/Proxmox-Enhanced-Configuration-Utility | shell | small | small | 5681 | 0.014 s | 17.7 MiB | 417768 |
| ublue-os/bazzite | shell | small | small | 2461 | 0.016 s | 15.3 MiB | 152645 |
| acmesh-official/acme.sh | shell | large | large | 52037 | 0.031 s | 35.5 MiB | 1666284 |
| omacom/omarchy | shell | medium | medium | 10372 | 0.269 s | 81.5 MiB | 38599 |
| testssl/testssl.sh | shell | medium | medium | 23746 | 0.051 s | 39.5 MiB | 462639 |
| kunchenguid/firstmate | shell | large | large | 103158 | 0.208 s | 173.7 MiB | 495181 |
| RROrg/rr | shell | small | small | 6394 | 0.018 s | 22.9 MiB | 347380 |
| community-scripts/ProxmoxVE | shell | large | large | 110490 | 0.049 s | 46.2 MiB | 2260937 |
| conversun/fnos-apps | shell | medium | medium | 15578 | 0.041 s | 19.6 MiB | 381058 |
| 233boy/v2ray | shell | small | small | 2757 | 0.010 s | 12.3 MiB | 270617 |
| hwdsl2/setup-ipsec-vpn | shell | small | small | 6430 | 0.011 s | 18.7 MiB | 592563 |
| xiaoyaDev/xiaoya-alist | shell | small | small | 9319 | 0.413 s | 91.6 MiB | 22580 |
| OthmanAdi/planning-with-files | shell | large | large | 56626 | 0.092 s | 85.6 MiB | 615289 |
| mbadolato/iTerm2-Color-Schemes | shell | large | large | 83337 | 0.175 s | 90.6 MiB | 477560 |
| prasanthrangan/hyprdots | shell | small | small | 3832 | 0.012 s | 15.1 MiB | 324085 |
| yuaotian/go-cursor-help | shell | small | small | 4186 | 0.011 s | 18.1 MiB | 370317 |
| HariSekhon/DevOps-Bash-tools | shell | large | large | 65117 | 0.062 s | 33.5 MiB | 1047598 |
| six2dez/reconftw | shell | medium | medium | 14298 | 0.016 s | 29.2 MiB | 867606 |
| zsh-users/zsh-syntax-highlighting | shell | small | small | 4313 | 0.012 s | 13.5 MiB | 374765 |
| mack-a/v2ray-agent | shell | medium | medium | 26985 | 0.053 s | 58.8 MiB | 513623 |
| teddysun/shadowsocks_install | shell | small | small | 3512 | 0.010 s | 14.9 MiB | 365305 |
| huifer/WellAlly-health | shell | small | small | 5098 | 0.015 s | 20.3 MiB | 334472 |
| v1s1t0r1sh3r3/airgeddon | shell | medium | medium | 30345 | 0.041 s | 44.4 MiB | 742037 |
| spaceship-prompt/spaceship-prompt | shell | small | small | 3047 | 0.011 s | 14.7 MiB | 265089 |
| grahampugh/erase-install | shell | small | small | 3946 | 0.034 s | 14.4 MiB | 114723 |
| pivpn/pivpn | shell | small | small | 5800 | 0.016 s | 15.9 MiB | 362971 |
| docker-mailserver/docker-mailserver | shell | small | small | 3805 | 0.015 s | 12.9 MiB | 259788 |
| hex/claude-council | shell | small | small | 5611 | 0.020 s | 23.5 MiB | 283886 |
| linux-surface/linux-surface | shell | small | small | 2488 | 0.009 s | 13.4 MiB | 273382 |
| kossakovsky/selfhost-ai | shell | small | small | 4950 | 0.012 s | 19.3 MiB | 424416 |
| SuperManito/LinuxMirrors | shell | medium | medium | 20653 | 0.022 s | 28.3 MiB | 922512 |
| eylenburg/linoffice | shell | small | small | 4336 | 0.011 s | 18.8 MiB | 395300 |
| termux/termux-packages | shell | large | large | 104500 | 0.529 s | 77.2 MiB | 197578 |
| attogram/bash-screensavers | shell | small | small | 2517 | 0.007 s | 11.8 MiB | 353992 |
| ohmybash/oh-my-bash | shell | medium | medium | 22736 | 0.024 s | 23.9 MiB | 955473 |
| z-shell/zi | shell | small | small | 9723 | 0.020 s | 28.0 MiB | 475626 |
| woniuzfb/aios | shell | large | large | 129386 | 0.168 s | 183.1 MiB | 770397 |
| zplug/zplug | shell | small | small | 4121 | 0.009 s | 13.2 MiB | 437100 |
| mishakorzik/AllHackingTools | shell | small | small | 7720 | 0.018 s | 22.8 MiB | 435507 |
| 1N3/Sn1per | shell | small | small | 7782 | 0.021 s | 28.5 MiB | 370313 |
| sorin-ionescu/prezto | shell | small | small | 2019 | 0.009 s | 12.1 MiB | 224603 |
| kaldi-asr/kaldi | shell | large | large | 298400 | 0.434 s | 422.2 MiB | 687498 |
| Bash-it/bash-it | shell | medium | medium | 16534 | 0.019 s | 19.9 MiB | 881572 |
| shibco/ableton-linux | shell | medium | medium | 35056 | 0.027 s | 37.1 MiB | 1319304 |
| bin456789/reinstall | shell | medium | medium | 11253 | 0.024 s | 30.4 MiB | 462000 |
| juewuy/ShellCrash | shell | medium | medium | 12514 | 0.018 s | 17.8 MiB | 701752 |
| google/oss-fuzz | shell | medium | medium | 29786 | 0.127 s | 82.7 MiB | 234682 |
| MariaDB/mariadb-docker | shell | medium | medium | 14149 | 0.017 s | 27.0 MiB | 832913 |
| Dicklesworthstone/claude_code_agent_farm | shell | medium | medium | 10035 | 0.012 s | 17.9 MiB | 862172 |
| wnlen/clash-for-linux | shell | medium | medium | 18472 | 0.021 s | 33.9 MiB | 885945 |
| RetroPie/RetroPie-Setup | shell | medium | medium | 25726 | 0.105 s | 33.7 MiB | 245639 |
| Gogh-Co/Gogh | shell | large | large | 52137 | 0.044 s | 37.8 MiB | 1174497 |
| armbian/build | shell | medium | medium | 26503 | 0.114 s | 45.7 MiB | 232803 |
| ChrisTitusTech/linutil | shell | medium | medium | 13361 | 0.030 s | 33.7 MiB | 451590 |
| Eric86777/vps-tcp-tune | shell | medium | medium | 23893 | 0.050 s | 37.4 MiB | 481079 |
| Aegrah/PANIX | shell | medium | medium | 15461 | 0.025 s | 24.1 MiB | 609603 |
| PeonPing/peon-ping | shell | medium | medium | 14796 | 0.038 s | 30.9 MiB | 388442 |
| akinomyoga/ble.sh | shell | large | large | 63530 | 0.040 s | 70.5 MiB | 1573573 |
| GameServerManagers/LinuxGSM | shell | medium | medium | 20397 | 0.023 s | 26.3 MiB | 868235 |
| ToyoDAdoubi/doubi | shell | medium | medium | 20546 | 0.022 s | 27.8 MiB | 954956 |
| hestiacp/hestiacp | shell | medium | medium | 16485 | 0.046 s | 51.8 MiB | 356322 |
| AryanVBW/LinuxDroid | shell | medium | medium | 17958 | 0.016 s | 17.7 MiB | 1106768 |
| nyldn/claude-octopus | shell | large | large | 76529 | 0.121 s | 103.6 MiB | 630782 |
| sno-ai/sno-station-skills | shell | medium | medium | 10149 | 0.026 s | 32.6 MiB | 395745 |
| bitnami/containers | shell | large | large | 230403 | 0.200 s | 152.9 MiB | 1153823 |
| fluffypony/dothething | shell | medium | medium | 11317 | 0.008 s | 13.7 MiB | 1341804 |
| jedi4ever/veewee | shell | medium | medium | 16531 | 0.033 s | 28.9 MiB | 497736 |
| leebaird/discover | shell | medium | medium | 25427 | 0.115 s | 49.3 MiB | 220752 |
| BrowserBox/BrowserBox | shell | medium | medium | 10110 | 0.026 s | 25.3 MiB | 390058 |
| e-m-b-a/emba | shell | medium | medium | 38773 | 0.028 s | 32.1 MiB | 1407058 |
| pexoai/pexo-skills | shell | medium | medium | 16182 | 0.019 s | 24.8 MiB | 863157 |
| kejilion/sh | shell | large | large | 217024 | 0.221 s | 264.6 MiB | 982791 |
| SamNet-dev/MTProxyMax | shell | medium | medium | 20039 | 0.053 s | 36.7 MiB | 379725 |
| scop/bash-completion | shell | medium | medium | 25796 | 0.030 s | 28.4 MiB | 864021 |
| replicatedhq/kURL | shell | large | large | 208436 | 0.285 s | 263.4 MiB | 732483 |
| StressOzz/Zapret-Manager | shell | large | large | 156213 | 0.025 s | 51.2 MiB | 6163160 |
| bioconda/bioconda-recipes | shell | large | large | 95323 | 0.423 s | 135.7 MiB | 225530 |
| centminmod/centminmod | shell | large | large | 117059 | 0.119 s | 131.6 MiB | 980700 |
| lavabit/robox | shell | large | large | 67914 | 0.061 s | 64.5 MiB | 1117759 |
| Cloud-Wala-Banda/Labs-Solutions | shell | large | large | 55577 | 0.068 s | 53.9 MiB | 817602 |
| Dicklesworthstone/agentic_coding_flywheel_setup | shell | large | large | 123502 | 0.187 s | 229.4 MiB | 659026 |
| zoddDev/dotfiles | shell | medium | medium | 18213 | 0.038 s | 22.0 MiB | 485270 |
| Gentleman-Programming/Gentleman.Dots | shell | medium | medium | 21610 | 0.046 s | 41.4 MiB | 467329 |
| dragoonDorise/EmuDeck | shell | medium | medium | 23171 | 0.032 s | 34.5 MiB | 719098 |
| Chachamaru127/claude-code-harness | shell | medium | medium | 38205 | 0.088 s | 95.5 MiB | 433362 |
| linuxeye/lnmp | shell | medium | medium | 14935 | 0.018 s | 24.1 MiB | 822499 |
| alexbelgium/hassio-addons | shell | medium | medium | 16048 | 0.034 s | 24.4 MiB | 478330 |
| matryer/xbar-plugins | shell | medium | medium | 18045 | 0.031 s | 37.2 MiB | 573112 |
| oneinstack/oneinstack | shell | medium | medium | 19691 | 0.022 s | 27.5 MiB | 904533 |
| 2dust/v2rayN | csharp | large | large | 52352 | 0.227 s | 62.7 MiB | 230518 |
| Unity-Technologies/HLODSystem | csharp | medium | medium | 11751 | 0.022 s | 19.6 MiB | 530613 |
| jellyfin/jellyfin | csharp | large | large | 160247 | 0.584 s | 217.2 MiB | 274404 |
| AutoDarkMode/Windows-Auto-Night-Mode | csharp | medium | medium | 20234 | 0.058 s | 29.1 MiB | 349466 |
| shadowsocks/shadowsocks-windows | csharp | medium | medium | 11184 | 0.068 s | 21.9 MiB | 164748 |
| MahApps/MahApps.Metro | csharp | large | large | 53020 | 0.170 s | 61.1 MiB | 311142 |
| PowerShell/PowerShell | csharp | large | large | 452692 | 0.543 s | 302.9 MiB | 834011 |
| restsharp/RestSharp | csharp | small | small | 5084 | 0.043 s | 27.6 MiB | 117501 |
| files-community/Files | csharp | large | large | 112925 | 0.110 s | 69.9 MiB | 1023935 |
| lepoco/wpfui | csharp | medium | medium | 45121 | 13.579 s | 448.9 MiB | 3323 |
| ShareX/ShareX | csharp | large | large | 213462 | 0.488 s | 144.0 MiB | 437037 |
| FluentValidation/FluentValidation | csharp | small | small | 6733 | 0.049 s | 28.3 MiB | 138080 |
| huiyadanli/RevokeMsgPatcher | csharp | small | small | 3593 | 0.019 s | 14.6 MiB | 186986 |
| bchavez/Bogus | csharp | small | small | 7652 | 0.055 s | 25.7 MiB | 140256 |
| dotnet/aspnetcore | csharp | large | large | 435465 | 87.645 s | 1558.5 MiB | 4968 |
| Perfare/Il2CppDumper | csharp | small | small | 9209 | 0.026 s | 18.2 MiB | 356029 |
| EasyHttp/EasyHttp | csharp | small | small | 2140 | 0.062 s | 13.0 MiB | 34256 |
| dotnet/yarp | csharp | medium | medium | 20942 | 0.177 s | 57.6 MiB | 118123 |
| linvi/tweetinvi | csharp | medium | medium | 41735 | 1.261 s | 159.4 MiB | 33109 |
| iOfficeAI/OfficeCLI | csharp | large | large | 193804 | 0.772 s | 200.5 MiB | 250897 |
| felixse/FluentTerminal | csharp | medium | medium | 23581 | 0.307 s | 37.2 MiB | 76841 |
| k1tbyte/Wand-Enhancer | csharp | small | small | 6247 | 0.092 s | 22.4 MiB | 68270 |
| LibreHardwareMonitor/LibreHardwareMonitor | csharp | large | large | 51387 | 0.427 s | 67.6 MiB | 120309 |
| DevToys-app/DevToys | csharp | medium | medium | 27868 | 0.207 s | 43.7 MiB | 134894 |
| reactiveui/refit | csharp | medium | medium | 44154 | 0.386 s | 65.0 MiB | 114443 |
| inthehand/32feet | csharp | large | large | 80795 | 2.124 s | 168.1 MiB | 38039 |
| AvaloniaUI/Avalonia | csharp | large | large | 330198 | 1.689 s | 393.7 MiB | 195551 |
| gibbed/SteamAchievementManager | csharp | small | small | 3516 | 0.123 s | 14.8 MiB | 28629 |
| ClassicDIY/ModbusTool | csharp | small | small | 3833 | 0.089 s | 14.6 MiB | 43119 |
| microsoft/calculator | csharp | medium | medium | 19563 | 0.140 s | 36.7 MiB | 139787 |
| git-ecosystem/git-credential-manager | csharp | medium | medium | 26256 | 0.228 s | 47.5 MiB | 115070 |
| microsoft/semantic-kernel | csharp | large | large | 87807 | 1.303 s | 289.4 MiB | 67414 |
| litedb-org/LiteDB | csharp | large | large | 72582 | 0.278 s | 143.3 MiB | 260918 |
| reactiveui/splat | csharp | medium | medium | 18262 | 0.294 s | 45.7 MiB | 62031 |
| BeyondDimension/SteamTools | csharp | large | large | 81916 | 0.388 s | 82.6 MiB | 211110 |
| SignalR/SignalR | csharp | medium | medium | 29142 | 1.569 s | 182.4 MiB | 18574 |
| andydbc/HologramShader | csharp | small | small | 8402 | 0.113 s | 17.6 MiB | 74520 |
| NickeManarin/ScreenToGif | csharp | large | large | 61444 | 0.211 s | 56.0 MiB | 291340 |
| HenJigg/wpf-abp | csharp | medium | medium | 45190 | 1.017 s | 154.0 MiB | 44419 |
| RayWangQvQ/BiliBiliToolPro | csharp | medium | medium | 20784 | 0.281 s | 43.4 MiB | 74027 |
| Unity-Technologies/UnityPlayground | csharp | medium | medium | 20329 | 0.101 s | 21.5 MiB | 201467 |
| icsharpcode/ILSpy | csharp | large | large | 190864 | 0.827 s | 219.2 MiB | 230706 |
| aritchie/userdialogs | csharp | small | small | 5810 | 0.047 s | 15.0 MiB | 122986 |
| QL-Win/QuickLook | csharp | medium | medium | 35433 | 9.762 s | 500.6 MiB | 3630 |
| nilaoda/N_m3u8DL-RE | csharp | medium | medium | 20968 | 0.113 s | 31.8 MiB | 185721 |
| aspnet/AspNetKatana | csharp | medium | medium | 27430 | 0.285 s | 63.1 MiB | 96268 |
| BepInEx/BepInEx | csharp | medium | medium | 10196 | 0.027 s | 20.4 MiB | 380322 |
| LykosAI/StabilityMatrix | csharp | large | large | 143544 | 0.485 s | 117.4 MiB | 295780 |
| codeproject/CodeProject.AI-Server | csharp | medium | medium | 13995 | 0.227 s | 36.2 MiB | 61698 |
| BCUninstaller/Bulk-Crap-Uninstaller | csharp | large | large | 53183 | 0.294 s | 49.1 MiB | 180726 |
| AssetRipper/AssetRipper | csharp | large | large | 79564 | 0.274 s | 81.4 MiB | 290254 |
| sbroenne/mcp-server-excel | csharp | large | large | 74562 | 0.426 s | 174.8 MiB | 174849 |
| QuantConnect/Lean | csharp | large | large | 301333 | 0.783 s | 505.2 MiB | 384792 |
| BornToBeRoot/NETworkManager | csharp | large | large | 86221 | 0.167 s | 103.7 MiB | 516941 |
| GtkSharp/GtkSharp | csharp | medium | medium | 38248 | 0.059 s | 48.9 MiB | 645984 |
| ntdevlabs/tiny11builder | csharp | small | small | 8238 | 0.022 s | 23.6 MiB | 369319 |
| JeffreySu/WeiXinMPSDK | csharp | large | large | 144874 | 1.445 s | 304.8 MiB | 100273 |
| 2881099/FreeRedis | csharp | medium | medium | 14911 | 0.034 s | 36.0 MiB | 437641 |
| STranslate/STranslate | csharp | medium | medium | 39721 | 0.054 s | 50.3 MiB | 737302 |
| Group3r/Group3r | csharp | medium | medium | 13835 | 0.058 s | 20.7 MiB | 237653 |
| ThreeMammals/Ocelot | csharp | medium | medium | 16393 | 0.075 s | 61.9 MiB | 217287 |
| kevin-montrose/Sigil | csharp | medium | medium | 16235 | 0.037 s | 31.7 MiB | 439443 |
| Mimetis/Dotmim.Sync | csharp | medium | medium | 41198 | 0.200 s | 196.7 MiB | 205809 |
| gitextensions/gitextensions | csharp | large | large | 117208 | 0.231 s | 145.5 MiB | 507351 |
| ical-org/ical.net | csharp | medium | medium | 13261 | 0.040 s | 36.5 MiB | 332171 |
| BluePointLilac/ContextMenuManager | csharp | medium | medium | 14286 | 0.078 s | 20.0 MiB | 182630 |
| ZyperWave/ZyperWinOptimize | csharp | small | small | 4584 | 0.019 s | 18.7 MiB | 240602 |
| BlogEngine/BlogEngine.NET | csharp | medium | medium | 40133 | 1.344 s | 268.2 MiB | 29859 |
| lively-community/lively | csharp | medium | medium | 31935 | 0.049 s | 29.5 MiB | 657355 |
| reactiveui/ReactiveUI | csharp | medium | medium | 36473 | 0.173 s | 100.8 MiB | 211174 |
| wudixiaop/ShaderlabVS | csharp | small | small | 2441 | 0.014 s | 13.4 MiB | 168674 |
| V1ck3s/octo-fiesta | csharp | medium | medium | 16669 | 0.030 s | 27.9 MiB | 551475 |
| TGSAN/CMWTAT_Digital_Edition | csharp | small | small | 6394 | 0.013 s | 14.9 MiB | 479984 |
| maximmax42/Discord-CustomRP | csharp | small | small | 3061 | 0.017 s | 17.0 MiB | 180576 |
| ppy/osu | csharp | large | large | 64996 | 0.637 s | 393.7 MiB | 102001 |
| beeradmoore/dlss-swapper | csharp | medium | medium | 20761 | 0.046 s | 31.6 MiB | 454565 |
| babalae/better-genshin-impact | csharp | large | large | 217186 | 0.258 s | 186.1 MiB | 841476 |
| EllanJiang/StarForce | csharp | small | small | 7974 | 0.017 s | 15.5 MiB | 465832 |
| hellzerg/optimizer | csharp | medium | medium | 26069 | 0.094 s | 48.2 MiB | 276263 |
| romanvht/ByeDPIManager | csharp | small | small | 2860 | 0.008 s | 13.2 MiB | 353105 |
| TheAlgorithms/C-Sharp | csharp | medium | medium | 16261 | 0.045 s | 40.7 MiB | 362931 |
| TheAxelander/OpenBudgeteer | csharp | medium | medium | 16489 | 0.069 s | 44.7 MiB | 239576 |
| PixiEditor/PixiEditor | csharp | large | large | 141570 | 0.150 s | 123.4 MiB | 944941 |
| uholeschak/ediabaslib | csharp | large | large | 426712 | 0.837 s | 394.4 MiB | 509947 |
| DapperLib/Dapper | csharp | medium | medium | 10612 | 0.030 s | 25.0 MiB | 359416 |
| SixLabors/ImageSharp | csharp | large | large | 397332 | 0.768 s | 590.9 MiB | 517468 |
| CoplayDev/unity-mcp | csharp | large | large | 86354 | 0.139 s | 114.5 MiB | 619467 |
| SebLague/Clouds | csharp | small | small | 6051 | 0.015 s | 17.9 MiB | 399938 |
| Orbmu2k/nvidiaProfileInspector | csharp | medium | medium | 17234 | 0.018 s | 21.2 MiB | 965193 |
| nilaoda/N_m3u8DL-CLI | csharp | small | small | 5889 | 0.141 s | 44.7 MiB | 41864 |
| valheimPlus/ValheimPlus | csharp | small | small | 8221 | 0.066 s | 19.9 MiB | 124779 |
| CCob/BeaconEye | csharp | small | small | 2813 | 0.012 s | 13.3 MiB | 226795 |
| misprit7/WireHead | csharp | small | small | 4477 | 0.013 s | 15.8 MiB | 332743 |
| mob-sakai/ParticleEffectForUGUI | csharp | small | small | 4968 | 0.008 s | 14.0 MiB | 592575 |
| frgnca/AudioDeviceCmdlets | csharp | small | small | 2941 | 0.010 s | 12.7 MiB | 309346 |
| slipster216/VertexPaint | csharp | small | small | 5128 | 0.014 s | 16.8 MiB | 357457 |
| VedalAI/neuro-sdk | csharp | small | small | 2824 | 0.010 s | 14.8 MiB | 282487 |
| dbrizov/NaughtyAttributes | csharp | small | small | 4091 | 0.088 s | 25.1 MiB | 46740 |
| OndrejNepozitek/Edgar-Unity | csharp | small | small | 9007 | 0.018 s | 16.9 MiB | 502755 |
| Unity-Technologies/ProjectTinySamples | csharp | small | small | 7677 | 0.017 s | 16.0 MiB | 458429 |
| keystonejs/keystone | typescript-javascript | large | large | 64285 | 0.070 s | 83.6 MiB | 912178 |
| open-slide/open-slide | typescript-javascript | large | large | 125745 | 0.054 s | 99.8 MiB | 2334075 |
| usekaneo/kaneo | typescript-javascript | large | large | 252983 | 0.223 s | 238.9 MiB | 1133420 |
| vercel/next.js | typescript-javascript | large | large | 1148860 | 17.519 s | 1898.3 MiB | 65577 |
| shadcn-ui/ui | typescript-javascript | large | large | 415871 | 0.407 s | 413.0 MiB | 1021259 |
| zuiidea/antd-admin | typescript-javascript | medium | medium | 10417 | 0.019 s | 26.0 MiB | 542421 |
| react/create-react-app | typescript-javascript | large | large | 56349 | 0.073 s | 116.1 MiB | 775636 |
| mui/material-ui | typescript-javascript | large | large | 577674 | 1.342 s | 448.4 MiB | 430568 |
| margelo/react-native-vision-camera | typescript-javascript | medium | medium | 12773 | 0.028 s | 29.2 MiB | 449247 |
| ChatGPTNextWeb/NextChat | typescript-javascript | medium | medium | 37605 | 0.023 s | 45.2 MiB | 1609051 |
| pmndrs/use-gesture | typescript-javascript | small | small | 5588 | 0.016 s | 18.5 MiB | 355086 |
| Ovyerus/prismaliser | typescript-javascript | small | small | 4203 | 0.415 s | 170.5 MiB | 10125 |
| meta/docusaurus | typescript-javascript | large | large | 55436 | 0.123 s | 68.7 MiB | 451480 |
| aws-amplify/amplify-js | typescript-javascript | large | large | 60232 | 0.141 s | 122.1 MiB | 427514 |
| makeplane/plane | typescript-javascript | large | large | 212939 | 0.306 s | 211.0 MiB | 696444 |
| projectstorm/react-diagrams | typescript-javascript | small | small | 8098 | 0.014 s | 18.7 MiB | 594905 |
| SyntaxUI/syntaxui | typescript-javascript | medium | medium | 10674 | 0.014 s | 18.6 MiB | 769977 |
| miurla/morphic | typescript-javascript | medium | medium | 41880 | 0.033 s | 53.8 MiB | 1266591 |
| tldraw/signia | typescript-javascript | small | small | 2556 | 0.011 s | 18.1 MiB | 224531 |
| tldraw/tldraw | typescript-javascript | large | large | 271441 | 0.227 s | 284.8 MiB | 1196204 |
| maotoumao/MusicFreeDesktop | typescript-javascript | medium | medium | 21206 | 0.020 s | 24.6 MiB | 1043609 |
| ayastreb/money-tracker | typescript-javascript | small | small | 6968 | 0.014 s | 17.0 MiB | 493479 |
| TanStack/query | typescript-javascript | large | large | 82121 | 0.215 s | 148.9 MiB | 381414 |
| webstudio-is/webstudio | typescript-javascript | large | large | 423435 | 0.906 s | 480.8 MiB | 467201 |
| victoralvesf/aonsoku | typescript-javascript | medium | medium | 33933 | 0.042 s | 36.8 MiB | 802768 |
| fireproof-storage/fireproof | typescript-javascript | medium | medium | 33763 | 0.050 s | 54.9 MiB | 676467 |
| benawad/dogehouse | typescript-javascript | medium | medium | 34873 | 2.269 s | 181.5 MiB | 15373 |
| reactive-resume/reactive-resume | typescript-javascript | large | large | 219098 | 0.167 s | 237.3 MiB | 1312045 |
| xitanggg/open-resume | typescript-javascript | small | small | 6116 | 0.043 s | 15.8 MiB | 142198 |
| payloadcms/payload | typescript-javascript | large | large | 415874 | 2.915 s | 665.1 MiB | 142649 |
| radix-ui/themes | typescript-javascript | medium | medium | 15714 | 0.021 s | 28.7 MiB | 762256 |
| OnsenUI/OnsenUI | typescript-javascript | medium | medium | 36420 | 0.051 s | 56.8 MiB | 712355 |
| AykutSarac/jsoncrack.com | typescript-javascript | small | small | 8237 | 0.013 s | 19.4 MiB | 613663 |
| uber/react-vis | typescript-javascript | medium | medium | 18648 | 0.021 s | 28.4 MiB | 898289 |
| code-forge-io/react-router-devtools | typescript-javascript | medium | medium | 18600 | 0.019 s | 24.4 MiB | 959066 |
| prevwong/craft.js | typescript-javascript | medium | medium | 10958 | 0.319 s | 122.9 MiB | 34309 |
| chvin/react-tetris | typescript-javascript | small | small | 3010 | 0.132 s | 31.1 MiB | 22875 |
| react-cosmos/react-cosmos | typescript-javascript | medium | medium | 19848 | 0.033 s | 33.5 MiB | 608219 |
| stackworx/formik-mui | typescript-javascript | small | small | 2978 | 0.010 s | 15.1 MiB | 294318 |
| xyflow/xyflow | typescript-javascript | medium | medium | 45226 | 0.041 s | 41.2 MiB | 1112668 |
| Gamote/lottie-react | typescript-javascript | small | small | 5230 | 0.015 s | 22.0 MiB | 356553 |
| omeralpi/shadcn-phone-input | typescript-javascript | small | small | 2583 | 0.009 s | 13.8 MiB | 301236 |
| react-toolbox/react-toolbox | typescript-javascript | medium | medium | 19470 | 0.023 s | 32.9 MiB | 861555 |
| garmeeh/next-seo | typescript-javascript | medium | medium | 22815 | 0.026 s | 33.8 MiB | 889221 |
| mat-sz/filedrop | typescript-javascript | small | small | 3939 | 0.009 s | 15.8 MiB | 425955 |
| markdoc/markdoc | typescript-javascript | small | small | 8194 | 0.017 s | 22.2 MiB | 491571 |
| LottieFiles/dotlottie-web | typescript-javascript | medium | medium | 17093 | 0.026 s | 37.5 MiB | 645748 |
| appbaseio/dejavu | typescript-javascript | small | small | 6905 | 0.011 s | 17.2 MiB | 616500 |
| stoatchat/for-legacy-web | typescript-javascript | medium | medium | 28511 | 0.728 s | 213.9 MiB | 39183 |
| jaredpalmer/formik | typescript-javascript | small | small | 8487 | 0.015 s | 22.1 MiB | 572664 |
| PanJiaChen/vue-element-admin | typescript-javascript | medium | medium | 10502 | 0.015 s | 17.9 MiB | 717231 |
| kiwiirc/kiwiirc | typescript-javascript | medium | medium | 15135 | 0.014 s | 22.2 MiB | 1108568 |
| bailicangdu/vue2-elm | typescript-javascript | small | small | 4236 | 0.055 s | 30.7 MiB | 77073 |
| docmirror/dev-sidecar | typescript-javascript | small | small | 8324 | 0.012 s | 20.7 MiB | 721562 |
| JakHuang/form-generator | typescript-javascript | small | small | 4247 | 14.294 s | 374.0 MiB | 297 |
| zxwk1998/vue-admin-better | typescript-javascript | small | small | 8928 | 0.022 s | 26.7 MiB | 406648 |
| Moonvy/OpenPromptStudio | typescript-javascript | small | small | 2383 | 0.012 s | 14.2 MiB | 198774 |
| vueComponent/ant-design-vue-pro | typescript-javascript | medium | medium | 11135 | 0.013 s | 18.1 MiB | 844309 |
| getgridea/gridea | typescript-javascript | small | small | 6670 | 0.011 s | 17.2 MiB | 607800 |
| woai3c/visual-drag-demo | typescript-javascript | small | small | 4345 | 0.009 s | 15.7 MiB | 486288 |
| GavinZhuLei/vue-form-making | typescript-javascript | small | small | 3404 | 2.696 s | 413.8 MiB | 1263 |
| HoshinoSuzumi/CTFever | typescript-javascript | small | small | 6228 | 0.025 s | 22.2 MiB | 252085 |
| lensh/vue-qq | typescript-javascript | small | small | 4027 | 0.019 s | 21.0 MiB | 213902 |
| elunez/eladmin-web | typescript-javascript | medium | medium | 10603 | 0.013 s | 19.2 MiB | 819268 |
| pearmini/colorfu | typescript-javascript | small | small | 3522 | 0.009 s | 13.8 MiB | 393895 |
| ymm-tech/gods-pen | typescript-javascript | medium | medium | 13203 | 1.242 s | 121.4 MiB | 10630 |
| zhengguorong/h5maker | typescript-javascript | small | small | 3131 | 0.016 s | 17.0 MiB | 196584 |
| iamdarcy/hioshop-admin | typescript-javascript | small | small | 6463 | 0.013 s | 17.2 MiB | 512127 |
| herozhou/vue-framework-wz | typescript-javascript | medium | medium | 14092 | 0.061 s | 64.5 MiB | 230647 |
| myliang/fish-ui | typescript-javascript | small | small | 5665 | 0.147 s | 60.8 MiB | 38521 |
| umicro/uView | typescript-javascript | medium | medium | 23352 | 0.023 s | 30.0 MiB | 1014211 |
| wdlhao/vue2-element-touzi-admin | typescript-javascript | small | small | 4409 | 0.009 s | 15.1 MiB | 510979 |
| alaboshu/alaweb | typescript-javascript | medium | medium | 14009 | 0.022 s | 23.9 MiB | 623876 |
| Simon-He95/markstream-vue | typescript-javascript | large | large | 170014 | 0.129 s | 147.7 MiB | 1321507 |
| chiflix/splayerx | typescript-javascript | medium | medium | 44152 | 0.030 s | 48.1 MiB | 1478009 |
| KlausSchaefers/quant-ux | typescript-javascript | large | large | 128113 | 0.060 s | 101.4 MiB | 2135452 |
| xiaozhu188/electron-vue-cloud-music | typescript-javascript | medium | medium | 13150 | 0.015 s | 19.9 MiB | 877769 |
| mainsail-crew/mainsail | typescript-javascript | medium | medium | 38999 | 0.031 s | 43.6 MiB | 1269373 |
| tuandm/laravue | typescript-javascript | medium | medium | 11048 | 2.010 s | 73.6 MiB | 5496 |
| hua1995116/musiccloudWebapp | typescript-javascript | medium | medium | 17066 | 0.025 s | 37.7 MiB | 681302 |
| vform666/variant-form | typescript-javascript | medium | medium | 12380 | 0.016 s | 20.1 MiB | 759016 |
| Exrick/xboot-front | typescript-javascript | medium | medium | 21661 | 0.016 s | 24.0 MiB | 1370331 |
| webmobiledev/vue-tradingview | typescript-javascript | medium | medium | 35288 | 0.662 s | 555.4 MiB | 53303 |
| fluidd-core/fluidd | typescript-javascript | medium | medium | 39279 | 0.033 s | 32.8 MiB | 1187846 |
| a54552239/pearProject | typescript-javascript | medium | medium | 12308 | 0.014 s | 21.5 MiB | 856994 |
| umicro/uView2.0 | typescript-javascript | medium | medium | 20293 | 0.018 s | 24.9 MiB | 1120103 |
| stavyan/TinyShop-UniApp | typescript-javascript | medium | medium | 22036 | 1.078 s | 117.5 MiB | 20433 |
| N3-components/N3-components | typescript-javascript | large | large | 179301 | 1.040 s | 274.4 MiB | 172463 |
| gongfuxiang/shopxo-uniapp | typescript-javascript | large | large | 180390 | 1.094 s | 297.7 MiB | 164825 |
| gooking/uni-app-mall | typescript-javascript | large | large | 154319 | 0.248 s | 200.2 MiB | 623365 |
| dcloudio/uni-admin | typescript-javascript | large | large | 67902 | 2.249 s | 218.6 MiB | 30189 |
| HolodexNet/Holodex | typescript-javascript | medium | medium | 21867 | 0.018 s | 29.5 MiB | 1197970 |
| FXLP/MarkTool | typescript-javascript | medium | medium | 17996 | 0.019 s | 25.5 MiB | 949300 |
| ITmonkey-cn/shopro-uniapp | typescript-javascript | medium | medium | 26214 | 0.021 s | 29.5 MiB | 1261403 |
| auto-i18n/auto-i18n-translation-plugins | typescript-javascript | medium | medium | 11593 | 0.014 s | 19.6 MiB | 814506 |
| MegEngine/MegSpot | typescript-javascript | medium | medium | 15026 | 0.087 s | 46.9 MiB | 172313 |
| Akryum/guijs | typescript-javascript | medium | medium | 22392 | 0.026 s | 29.9 MiB | 873063 |
| SNFocus/approvalFlow | typescript-javascript | medium | medium | 20168 | 0.012 s | 23.7 MiB | 1665372 |
| ClickerMonkey/dayspan-vuetify | typescript-javascript | medium | medium | 10090 | 0.022 s | 27.2 MiB | 464589 |
| Tucsky/aggr | typescript-javascript | medium | medium | 33619 | 0.020 s | 33.2 MiB | 1693485 |
| galaxy-s10/billd-desk | typescript-javascript | small | small | 9987 | 0.012 s | 19.8 MiB | 824773 |
| zouzhibin/zb-admin | typescript-javascript | medium | medium | 12797 | 0.016 s | 21.8 MiB | 790459 |
| CorentinTh/it-tools | typescript-javascript | small | small | 9618 | 0.023 s | 19.4 MiB | 427349 |
| readpage/undraw-ui | typescript-javascript | small | small | 8180 | 0.013 s | 18.3 MiB | 612650 |
| jiangrui1994/CloudSaver | typescript-javascript | small | small | 4181 | 0.010 s | 16.4 MiB | 420011 |
| dromara/go-view | typescript-javascript | medium | medium | 22485 | 0.028 s | 25.2 MiB | 803041 |
| Hiram-Wong/zyfun | typescript-javascript | large | large | 144839 | 0.135 s | 197.3 MiB | 1072278 |
| quasarframework/quasar | typescript-javascript | large | large | 127459 | 0.174 s | 214.3 MiB | 730927 |
| snapshot-labs/snapshot-v1 | typescript-javascript | medium | medium | 28785 | 0.020 s | 26.9 MiB | 1445583 |
| HalseySpicy/Geeker-Admin | typescript-javascript | small | small | 8691 | 0.015 s | 19.4 MiB | 571342 |
| youzan/vant | typescript-javascript | medium | medium | 41040 | 0.039 s | 39.4 MiB | 1047926 |
| thinkgem/jeesite | typescript-javascript | medium | medium | 49070 | 0.052 s | 56.2 MiB | 944274 |
| FreeTubeApp/FreeTube | typescript-javascript | medium | medium | 34861 | 0.020 s | 34.9 MiB | 1785287 |
| romainsimon/uisfx | typescript-javascript | small | small | 4665 | 0.013 s | 18.7 MiB | 356972 |
| vueuse/vueuse | typescript-javascript | medium | medium | 26071 | 0.043 s | 49.7 MiB | 611635 |
| HuLaSpark/HuLa | typescript-javascript | large | large | 51321 | 21.213 s | 271.5 MiB | 2419 |
| antfu-collective/icones | typescript-javascript | small | small | 6920 | 0.010 s | 17.7 MiB | 661802 |
| AutomaApp/automa | typescript-javascript | medium | medium | 38088 | 0.021 s | 31.9 MiB | 1824986 |
| BaudDance/SerialAssistant | typescript-javascript | medium | medium | 10174 | 0.015 s | 21.8 MiB | 678514 |
| MoeKoeMusic/MoeKoeMusic | typescript-javascript | medium | medium | 18113 | 0.013 s | 25.2 MiB | 1418278 |
| lin-xin/vue-manage-system | typescript-javascript | small | small | 2946 | 0.010 s | 14.2 MiB | 296970 |
| VueTorrent/VueTorrent | typescript-javascript | medium | medium | 16927 | 0.018 s | 24.6 MiB | 935260 |
| yangzongzhuan/RuoYi-Vue3 | typescript-javascript | medium | medium | 11407 | 0.015 s | 21.2 MiB | 781904 |
| lkw199711/smanga | typescript-javascript | medium | medium | 25185 | 0.029 s | 31.7 MiB | 870701 |
| Datlyfe/jira_clone | typescript-javascript | small | small | 4442 | 0.010 s | 16.5 MiB | 452896 |
| jd-opensource/nutui | typescript-javascript | medium | medium | 49371 | 0.059 s | 51.1 MiB | 840778 |
| newbee-ltd/newbee-mall-vue3-app | typescript-javascript | small | small | 5520 | 0.009 s | 19.8 MiB | 581320 |
| elk-zone/elk | typescript-javascript | medium | medium | 14317 | 0.016 s | 21.8 MiB | 880125 |
| doocs/md | typescript-javascript | medium | medium | 49236 | 0.036 s | 52.6 MiB | 1356720 |
| x007xyz/flycut | typescript-javascript | small | small | 5857 | 0.013 s | 18.6 MiB | 454596 |
| jekip/naive-ui-admin | typescript-javascript | medium | medium | 11000 | 0.015 s | 18.9 MiB | 723561 |
| macrozheng/mall-admin-web | typescript-javascript | medium | medium | 11927 | 0.429 s | 114.7 MiB | 27776 |
| zyronon/TypeWords | typescript-javascript | medium | medium | 29319 | 0.342 s | 82.2 MiB | 85620 |
| EKKOLearnAI/ekko-studio | typescript-javascript | large | large | 313235 | 0.197 s | 306.7 MiB | 1591616 |
| october-coder/api-check | typescript-javascript | small | small | 4317 | 0.008 s | 15.8 MiB | 530368 |
| homer-dashboard/homer | typescript-javascript | small | small | 5020 | 0.010 s | 15.9 MiB | 485744 |
| hslr-s/sun-panel | typescript-javascript | small | small | 8354 | 0.020 s | 23.2 MiB | 423676 |
| kaangiray26/geddit-app | typescript-javascript | small | small | 3543 | 0.011 s | 17.3 MiB | 333579 |
| varletjs/varlet | typescript-javascript | medium | medium | 41250 | 0.054 s | 46.6 MiB | 760879 |
| kinopio-club/kinopio-client | typescript-javascript | large | large | 54932 | 0.039 s | 54.4 MiB | 1411181 |
| Hacker233/resume-design | typescript-javascript | large | large | 95396 | 0.120 s | 81.0 MiB | 796970 |
| JosephusPaye/Keen-UI | typescript-javascript | large | large | 85062 | 0.630 s | 211.4 MiB | 134932 |
| yudaocode/yudao-ui-admin-vue3 | typescript-javascript | large | large | 244434 | 0.269 s | 163.3 MiB | 908358 |
| itq5/OpenClaw-Admin | typescript-javascript | large | large | 55828 | 0.030 s | 52.4 MiB | 1890251 |
| yenche123/liubai | typescript-javascript | large | large | 105213 | 0.065 s | 63.8 MiB | 1619995 |
| epicmaxco/vuestic-ui | typescript-javascript | large | large | 65906 | 0.092 s | 87.9 MiB | 712531 |
| arco-design/arco-design-vue | typescript-javascript | large | large | 123587 | 0.076 s | 103.6 MiB | 1620962 |
| Simon-He95/markstream-vue | typescript-javascript | large | large | 170014 | 0.131 s | 152.2 MiB | 1295843 |
| KunMoe/kun-galgame-forum | typescript-javascript | large | large | 58586 | 0.164 s | 189.9 MiB | 357792 |
| staniel359/muffon | typescript-javascript | large | large | 93925 | 0.214 s | 52.1 MiB | 439539 |
| ChrisTitusTech/winutil | powershell | small | small | 9801 | 0.377 s | 38.9 MiB | 25990 |
| javaht/claude-desktop-zh-cn | powershell | small | small | 7854 | 0.142 s | 52.6 MiB | 55412 |
| Raphire/Win11Debloat | powershell | medium | medium | 12181 | 0.272 s | 31.3 MiB | 44789 |
| TonF1917/claude-desktop-multiple-windows-different-api | powershell | small | small | 2907 | 0.093 s | 21.5 MiB | 31267 |
| zhaoxuya520/reverse-skill | powershell | small | small | 7176 | 0.096 s | 27.9 MiB | 74762 |
| Orange-Cyberdefense/GOAD | powershell | small | small | 3700 | 0.469 s | 65.7 MiB | 7897 |
| dahlbyk/posh-git | powershell | small | small | 2724 | 0.018 s | 16.7 MiB | 150111 |
| JulianHayward/Azure-MG-Sub-Governance-Reporting | powershell | large | large | 70080 | 0.149 s | 88.2 MiB | 470110 |
| ScoopInstaller/Scoop | powershell | small | small | 8331 | 0.032 s | 21.5 MiB | 262905 |
| SpotX-Official/SpotX | powershell | small | small | 6695 | 0.038 s | 25.0 MiB | 174480 |
| Atlas-OS/Atlas | powershell | medium | medium | 41385 | 0.853 s | 239.7 MiB | 48527 |
| hak5/usbrubberducky-payloads | powershell | small | small | 4214 | 0.128 s | 20.5 MiB | 32915 |
| RamblingCookieMonster/PowerShell | powershell | small | small | 5041 | 0.055 s | 16.2 MiB | 92064 |
| T0pCyber/hawk | powershell | small | small | 6390 | 0.109 s | 19.9 MiB | 58405 |
| zoicware/RemoveWindowsAI | powershell | small | small | 5414 | 0.126 s | 18.8 MiB | 43046 |
| actions/runner-images | powershell | small | small | 7136 | 0.236 s | 29.0 MiB | 30249 |
| danielbohannon/Invoke-DOSfuscation | powershell | small | small | 7001 | 0.073 s | 25.3 MiB | 95369 |
| microsoft/sql-server-samples | powershell | medium | medium | 17676 | 46.868 s | 1275.9 MiB | 377 |
| samratashok/nishang | powershell | medium | medium | 13231 | 0.182 s | 41.1 MiB | 72889 |
| danielbohannon/Invoke-Obfuscation | powershell | small | small | 3946 | 0.054 s | 18.4 MiB | 72668 |
| farag2/Sophia-Script-for-Windows | powershell | large | large | 87241 | 0.405 s | 98.5 MiB | 215347 |
| itm4n/PrivescCheck | powershell | medium | medium | 15188 | 0.081 s | 28.0 MiB | 188174 |
| Azure/Azure-Network-Security | powershell | small | small | 3474 | 0.109 s | 24.2 MiB | 31957 |
| rmbolger/Posh-ACME | powershell | medium | medium | 25041 | 0.184 s | 39.0 MiB | 135914 |
| microsoft/WindowsDeveloperConfig | powershell | medium | medium | 23778 | 0.172 s | 52.0 MiB | 138106 |
| pester/Pester | powershell | medium | medium | 32014 | 0.143 s | 44.5 MiB | 223307 |
| vinijmoura/Azure-DevOps | powershell | small | small | 3291 | 0.115 s | 18.1 MiB | 28675 |
| fleschutz/PowerShell | powershell | medium | medium | 21562 | 0.094 s | 38.0 MiB | 229539 |
| dafthack/MailSniper | powershell | small | small | 3411 | 0.037 s | 18.8 MiB | 91445 |
| cyberark/SkyArk | powershell | small | small | 2869 | 0.031 s | 16.7 MiB | 93459 |
| LuemmelSec/Pentest-Tools-Collection | powershell | small | small | 8725 | 0.245 s | 36.0 MiB | 35549 |
| mattifestation/PowerShellArsenal | powershell | small | small | 5834 | 0.086 s | 19.8 MiB | 67533 |
| devblackops/Terminal-Icons | powershell | medium | medium | 12277 | 0.184 s | 24.2 MiB | 66756 |
| lazywinadmin/PowerShell | powershell | small | small | 6959 | 0.076 s | 18.4 MiB | 91229 |
| cisagov/ScubaGear | powershell | medium | medium | 39417 | 0.238 s | 61.1 MiB | 165631 |
| invictus-ir/Microsoft-Extractor-Suite | powershell | small | small | 8955 | 0.044 s | 22.8 MiB | 205369 |
| dataplat/dbatools | powershell | large | large | 124330 | 0.776 s | 212.7 MiB | 160317 |
| Al1ex/Pentest-tools | powershell | large | large | 91224 | 0.456 s | 145.8 MiB | 200088 |
| RedSiege/WMImplant | powershell | small | small | 2903 | 0.023 s | 14.4 MiB | 125904 |
| NetSPI/PowerUpSQL | powershell | medium | medium | 19866 | 1.117 s | 392.4 MiB | 17780 |
| FuzzySecurity/PowerShell-Suite | powershell | small | small | 5716 | 1.489 s | 748.9 MiB | 3838 |
| dfinke/ImportExcel | powershell | small | small | 8756 | 0.108 s | 25.1 MiB | 80811 |
| 0x6d69636b/windows_hardening | powershell | small | small | 2645 | 0.064 s | 16.9 MiB | 41194 |
| Arjun-Ingole/hop | powershell | small | small | 5272 | 0.092 s | 40.1 MiB | 57097 |
| AzureAD/AzureADAssessment | powershell | small | small | 4957 | 0.047 s | 18.2 MiB | 104564 |
| rvrsh3ll/Misc-Powershell-Scripts | powershell | small | small | 2982 | 0.112 s | 15.9 MiB | 26618 |
| AdrianVollmer/PowerHub | powershell | large | large | 176443 | 0.823 s | 133.9 MiB | 214337 |
| AutomatedLab/AutomatedLab | powershell | large | large | 55526 | 0.123 s | 58.1 MiB | 449824 |
| ahmedkhlief/Ninja | powershell | medium | medium | 12749 | 0.109 s | 59.4 MiB | 117328 |
| PowerShellEmpire/PowerTools | powershell | medium | medium | 11093 | 0.131 s | 30.8 MiB | 84689 |
| Micke-K/IntuneManagement | powershell | medium | medium | 27696 | 0.082 s | 41.5 MiB | 337601 |
| nettitude/PoshC2 | powershell | large | large | 90028 | 1.137 s | 143.6 MiB | 79192 |
| Yamato-Security/WELA-deprecated | powershell | medium | medium | 26415 | 0.308 s | 34.1 MiB | 85746 |
| admindroid-community/powershell-scripts | powershell | medium | medium | 38369 | 0.100 s | 35.9 MiB | 383295 |
| LETHAL-FORENSICS/MemProcFS-Analyzer | powershell | medium | medium | 10547 | 0.128 s | 34.1 MiB | 82717 |
| MicrosoftDocs/Virtualization-Documentation | powershell | medium | medium | 20309 | 0.702 s | 55.6 MiB | 28915 |
| alanrenouf/vCheck-vSphere | powershell | medium | medium | 16485 | 0.028 s | 18.9 MiB | 583799 |
| In3x0rabl3/OSEP | powershell | medium | medium | 32133 | 0.260 s | 82.4 MiB | 123403 |
| scriptrunner/ActionPacks | powershell | large | large | 95256 | 0.281 s | 62.1 MiB | 338540 |
| RainbowMiner/RainbowMiner | powershell | large | large | 64756 | 1.042 s | 142.0 MiB | 62141 |
| microsoft/ARI | powershell | medium | medium | 19089 | 0.229 s | 40.7 MiB | 83259 |
| microsoft/hve-core | powershell | medium | medium | 33398 | 0.707 s | 233.3 MiB | 47207 |
| d0nkeys/redteam | powershell | medium | medium | 13484 | 0.138 s | 27.4 MiB | 97927 |
| FriendsOfMDT/PSD | powershell | medium | medium | 13155 | 0.097 s | 29.0 MiB | 135479 |
| Gerenios/AADInternals | powershell | medium | medium | 27789 | 0.127 s | 34.0 MiB | 219313 |
| davehull/Kansa | powershell | medium | medium | 14039 | 0.146 s | 23.5 MiB | 96385 |
| LETHAL-FORENSICS/Microsoft-Analyzer-Suite | powershell | medium | medium | 19496 | 0.368 s | 50.7 MiB | 53034 |
| GS-ZeroHook/ZeroHook | powershell | large | large | 123145 | 1.094 s | 265.4 MiB | 112536 |
| soteria-security/365Inspect | powershell | medium | medium | 41013 | 0.170 s | 39.3 MiB | 241902 |
| ios12checker/Windows-Maintenance-Tool | powershell | large | large | 72640 | 0.491 s | 119.9 MiB | 147800 |
| EvotecIT/Testimo | powershell | medium | medium | 11756 | 0.073 s | 19.4 MiB | 161549 |
| silverhack/monkey365 | powershell | large | large | 67778 | 0.732 s | 78.1 MiB | 92538 |
| MSEndpointMgr/ConfigMgr | powershell | medium | medium | 17762 | 0.130 s | 28.2 MiB | 136138 |
| Johnng007/Live-Forensicator | powershell | medium | medium | 20339 | 0.242 s | 55.5 MiB | 83988 |
| microsoft/PowerShellForGitHub | powershell | medium | medium | 13902 | 0.162 s | 27.3 MiB | 85801 |
| microsoft/PowerStig | powershell | medium | medium | 21349 | 0.148 s | 26.0 MiB | 144480 |
| maurice-daly/DriverAutomationTool | powershell | large | large | 67895 | 0.311 s | 123.8 MiB | 218323 |
| microsoft/CSS-Exchange | powershell | large | large | 83103 | 0.220 s | 80.3 MiB | 377974 |
| maester365/maester | powershell | large | large | 50488 | 1.358 s | 272.1 MiB | 37182 |
| comol/ai_rules_1c | powershell | large | large | 125816 | 1.379 s | 248.9 MiB | 91231 |
| nettitude/PoshC2_Old | powershell | large | large | 54318 | 0.333 s | 80.9 MiB | 163171 |
| Mr-Nlce/PCVR-Mods-Installer-Hub | powershell | large | large | 190769 | 1.047 s | 224.0 MiB | 182216 |
| directorcia/Office365 | powershell | large | large | 58673 | 0.221 s | 79.0 MiB | 265874 |
| CompassSecurity/EntraFalcon | powershell | large | large | 58501 | 0.097 s | 61.7 MiB | 603006 |
| PowershellFrameworkCollective/psframework | powershell | medium | medium | 17556 | 0.619 s | 34.8 MiB | 28377 |
| rbalsleyMSFT/FFU | powershell | medium | medium | 34815 | 0.083 s | 51.6 MiB | 419962 |
| Set-OutlookSignatures/Set-OutlookSignatures | powershell | medium | medium | 14842 | 0.185 s | 34.5 MiB | 80407 |
| potatoqualitee/kbupdate | powershell | medium | medium | 27682 | 0.131 s | 35.4 MiB | 210654 |
| dsccommunity/ActiveDirectoryDsc | powershell | medium | medium | 12840 | 0.314 s | 57.7 MiB | 40888 |
| dsccommunity/SqlServerDsc | powershell | large | large | 52455 | 0.984 s | 146.5 MiB | 53314 |
| vanvfields/Microsoft-365 | powershell | large | large | 54268 | 0.070 s | 27.5 MiB | 779664 |
| rfennell/AzurePipelines | powershell | medium | medium | 40861 | 0.295 s | 59.2 MiB | 138700 |
| NetSPI/PowerShell | powershell | large | large | 118738 | 3.587 s | 370.6 MiB | 33100 |
| WesleyWong420/OPSEC-Tradecraft | powershell | large | large | 53303 | 0.393 s | 80.3 MiB | 135683 |
| webmd-health-services/Carbon | powershell | medium | medium | 22310 | 0.259 s | 36.0 MiB | 86242 |
| VirtualEngine/Lability | powershell | medium | medium | 28264 | 0.119 s | 29.8 MiB | 238199 |
| Azure-Samples/azure-files-samples | powershell | medium | medium | 13892 | 0.272 s | 36.5 MiB | 51085 |
| pldmgg/misc-powershell | powershell | large | large | 63299 | 0.285 s | 80.2 MiB | 222219 |
| azsk/DevOpsKit | powershell | large | large | 63075 | 0.260 s | 72.0 MiB | 242764 |
| microsoftgraph/entra-powershell | powershell | large | large | 81695 | 0.619 s | 107.1 MiB | 132025 |

Largest repository: stablyai/orca with 3455327 Production lines, 3.279 s median wall time, and 2467.2 MiB peak RSS.

## Before-after case studies

Each study measures the Production Source set at two pinned commits with the binary above.
The report holds commit references and Metric ratios only, never source excerpts.

### nektos/act 2bb3e74

feat: split job steps into its own files/structs (#1004)

Repository: <https://github.com/nektos/act>

Before: `5d7027dc3fc6a16e2023ffa1ebac93f1c667786e`; after: `2bb3e74616f86ece6a11cd854ad54701542410fd`.

| Metric | Before | After |
| --- | --- | --- |
| Production lines | 6968 | 7219 |
| Erosion | 0.4324 | 0.4118 |
| Cognitive complexity | 0.4203 | 0.4081 |
| Verbosity | 0.0019 | 0.0018 |
| Duplication | 0.0412 | 0.0400 |
| Import cycles | 0.0000 | 0.0000 |

### restic/restic 4b70bba

Split Scanner from Archiver, refactor Progress

Repository: <https://github.com/restic/restic>

Before: `a93bc3c9917a12a1051af83911a726c79f309b34`; after: `4b70bba588304ee254a5c580443ada7dd277e1e1`.

| Metric | Before | After |
| --- | --- | --- |
| Production lines | 3837 | 3917 |
| Erosion | 0.4583 | 0.4417 |
| Cognitive complexity | 0.4564 | 0.4359 |
| Verbosity | 0.0044 | 0.0038 |
| Duplication | 0.0774 | 0.0758 |
| Import cycles | 0.0000 | 0.0000 |

### avidianity/codeint Workstream 1

Workstream 1 maintainability foundation: single Metric registry, built-in plugins behind the host, and five 1,000-line core files split

Repository: <https://github.com/avidianity/codeint>

Before: `8e3f49d5024ba64c5f93e8f71013a8079a495d80`; after: `9c532f069caa54107675551652c265060fa7e156`.

| Metric | Before | After |
| --- | --- | --- |
| Production lines | 58764 | 59605 |
| Erosion | 0.0733 | 0.0730 |
| Cognitive complexity | 0.0558 | 0.0555 |
| Verbosity | 0.0004 | 0.0004 |
| Duplication | 0.0089 | 0.0083 |
| Import cycles | 0.0138 | 0.0000 |

## Repositories

| Repository | Commit | Result |
| --- | --- | --- |
| [morluto/rea](https://github.com/morluto/rea) | `412f92736e09` | not checked (exit code 0) |
| [keystonejs/keystone](https://github.com/keystonejs/keystone) | `c34ec685c3af` | not checked (exit code 0) |
| [sc-forks/solidity-coverage](https://github.com/sc-forks/solidity-coverage) | `8e52fd7eae73` | not checked (exit code 0) |
| [aurora-opensource/streetscape.gl](https://github.com/aurora-opensource/streetscape.gl) | `befae1354ca8` | not checked (exit code 0) |
| [gitkraken/vscode-gitlens](https://github.com/gitkraken/vscode-gitlens) | `195975d423d9` | not checked (exit code 0) |
| [affaan-m/ECC](https://github.com/affaan-m/ECC) | `4adeee6732a1` | not checked (exit code 0) |
| [deepseek-ai/deepseek-harness](https://github.com/deepseek-ai/deepseek-harness) | `4b399c39a6d1` | not checked (exit code 0) |
| [cloudflare/computer](https://github.com/cloudflare/computer) | `46f8d4af3a5a` | not checked (exit code 0) |
| [swamp-club/swamp](https://github.com/swamp-club/swamp) | `2d6f287adbd3` | not checked (exit code 0) |
| [react/react](https://github.com/react/react) | `edae846a9a17` | not checked (exit code 0) |
| [cloudflare/moltworker](https://github.com/cloudflare/moltworker) | `7b00c1d72921` | not checked (exit code 0) |
| [haydenull/logseq-plugin-agenda](https://github.com/haydenull/logseq-plugin-agenda) | `7cffbeeab9e9` | not checked (exit code 0) |
| [anomalyco/opencode](https://github.com/anomalyco/opencode) | `7bfda96047ae` | not checked (exit code 0) |
| [guopenghui/obsidian-language-learner](https://github.com/guopenghui/obsidian-language-learner) | `eea07a3f4715` | not checked (exit code 0) |
| [vuejs/vue](https://github.com/vuejs/vue) | `9e8870794008` | not checked (exit code 0) |
| [open-slide/open-slide](https://github.com/open-slide/open-slide) | `30b9f7f93fbb` | not checked (exit code 0) |
| [joBr99/nspanel-lovelace-ui](https://github.com/joBr99/nspanel-lovelace-ui) | `0006c6a9e72e` | not checked (exit code 0) |
| [n8n-io/n8n](https://github.com/n8n-io/n8n) | `467bcd35b9a5` | not checked (exit code 0) |
| [evolus/pencil](https://github.com/evolus/pencil) | `3fc5856b6041` | not checked (exit code 0) |
| [lobehub/lobe-vidol](https://github.com/lobehub/lobe-vidol) | `fa50051cfeaf` | not checked (exit code 0) |
| [firecrawl/firecrawl](https://github.com/firecrawl/firecrawl) | `cb8e1c09106e` | not checked (exit code 0) |
| [oblador/react-native-animatable](https://github.com/oblador/react-native-animatable) | `dfd7413734eb` | not checked (exit code 0) |
| [appandflow/react-native-ease](https://github.com/appandflow/react-native-ease) | `edbbccd9b6dd` | not checked (exit code 0) |
| [DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail) | `ebd8654c2c62` | not checked (exit code 0) |
| [PierreBeucher/cloudypad](https://github.com/PierreBeucher/cloudypad) | `b5925952099a` | not checked (exit code 0) |
| [modem-dev/hunk](https://github.com/modem-dev/hunk) | `015d39bf325c` | not checked (exit code 0) |
| [microsoft/vscode](https://github.com/microsoft/vscode) | `e8b6d8b54673` | not checked (exit code 0) |
| [usekaneo/kaneo](https://github.com/usekaneo/kaneo) | `e46680d28a00` | not checked (exit code 0) |
| [blocktronics/moebius](https://github.com/blocktronics/moebius) | `1f624d62654d` | not checked (exit code 0) |
| [elie222/rakazo](https://github.com/elie222/rakazo) | `d1a0eb6d058e` | not checked (exit code 0) |
| [clash-verge-rev/clash-verge-rev](https://github.com/clash-verge-rev/clash-verge-rev) | `1daee71a9e10` | not checked (exit code 0) |
| [DevExpress/testcafe](https://github.com/DevExpress/testcafe) | `3e933c682f24` | not checked (exit code 0) |
| [webdriverio/webdriverio](https://github.com/webdriverio/webdriverio) | `f50ab796927b` | not checked (exit code 0) |
| [anthropics/claude-code](https://github.com/anthropics/claude-code) | `2287e8ceed6e` | not checked (exit code 0) |
| [mattdelacdev/WOW](https://github.com/mattdelacdev/WOW) | `c248bd26104b` | not checked (exit code 0) |
| [PicGo/PicGo-Core](https://github.com/PicGo/PicGo-Core) | `9193ec072f07` | not checked (exit code 0) |
| [hiteshchoudhary/apihub](https://github.com/hiteshchoudhary/apihub) | `3163bf09d9ee` | not checked (exit code 0) |
| [swimlane/ngx-graph](https://github.com/swimlane/ngx-graph) | `39b2a8405d71` | not checked (exit code 0) |
| [iptv-org/iptv](https://github.com/iptv-org/iptv) | `8ff1c0aa6acc` | not checked (exit code 0) |
| [kody-hq/kody](https://github.com/kody-hq/kody) | `f6914a6f5a5d` | not checked (exit code 0) |
| [vercel/next.js](https://github.com/vercel/next.js) | `0173455ce606` | not checked (exit code 0) |
| [sghall/resonance](https://github.com/sghall/resonance) | `987eba30c99c` | not checked (exit code 0) |
| [jae-jae/Camtd](https://github.com/jae-jae/Camtd) | `23bb622a686d` | not checked (exit code 0) |
| [garrytan/gstack](https://github.com/garrytan/gstack) | `306ff23b9d2b` | not checked (exit code 0) |
| [stablyai/orca](https://github.com/stablyai/orca) | `d456987d232c` | not checked (exit code 0) |
| [reactjs/zh-hans.react.dev](https://github.com/reactjs/zh-hans.react.dev) | `4474b5d1e015` | not checked (exit code 0) |
| [excalidraw/excalidraw](https://github.com/excalidraw/excalidraw) | `dabd83c4aa6b` | not checked (exit code 0) |
| [anvaka/city-roads](https://github.com/anvaka/city-roads) | `a665d3977796` | not checked (exit code 0) |
| [LING71671/Open-ClaudeCode](https://github.com/LING71671/Open-ClaudeCode) | `1f0fab6b70c9` | not checked (exit code 0) |
| [shadcn-ui/ui](https://github.com/shadcn-ui/ui) | `0e5b2e621a9e` | not checked (exit code 0) |
| [Denrox/nestjs-microservices-example](https://github.com/Denrox/nestjs-microservices-example) | `112c1d352157` | not checked (exit code 0) |
| [earendil-works/pi](https://github.com/earendil-works/pi) | `129c326a4b63` | not checked (exit code 0) |
| [nodejs/node](https://github.com/nodejs/node) | `eaf46fc7a994` | not checked (exit code 0) |
| [purifycss/purifycss](https://github.com/purifycss/purifycss) | `be52c1c6b1b6` | not checked (exit code 0) |
| [seo-skills/seo-audit-skill](https://github.com/seo-skills/seo-audit-skill) | `f43ba12d6589` | not checked (exit code 0) |
| [TauricResearch/TradingAgents](https://github.com/TauricResearch/TradingAgents) | `121265d18d46` | not checked (exit code 0) |
| [a-ghorbani/pocketpal-ai](https://github.com/a-ghorbani/pocketpal-ai) | `25b1c1c495c8` | not checked (exit code 0) |
| [Leonxlnx/taste-skill](https://github.com/Leonxlnx/taste-skill) | `952435f63ace` | not checked (exit code 0) |
| [ChrisAbdo/MotionVariants](https://github.com/ChrisAbdo/MotionVariants) | `aca142d6027f` | not checked (exit code 0) |
| [addyosmani/agent-skills](https://github.com/addyosmani/agent-skills) | `e997ac5b9a74` | not checked (exit code 0) |
| [codebymitch/TitanBot](https://github.com/codebymitch/TitanBot) | `c59378a52a66` | not checked (exit code 0) |
| [DataV-Team/DataV-React](https://github.com/DataV-Team/DataV-React) | `423998d8ebe6` | not checked (exit code 0) |
| [yang991178/fluent-reader](https://github.com/yang991178/fluent-reader) | `591207030975` | not checked (exit code 0) |
| [mulaRahul/keyviz](https://github.com/mulaRahul/keyviz) | `a2be40778aa3` | not checked (exit code 0) |
| [shahabyazdi/react-multi-date-picker](https://github.com/shahabyazdi/react-multi-date-picker) | `ad739ff1a5e3` | not checked (exit code 0) |
| [Netflix-Skunkworks/sketchy](https://github.com/Netflix-Skunkworks/sketchy) | `24909d660955` | not checked (exit code 0) |
| [star-history/star-history](https://github.com/star-history/star-history) | `8f5608175d95` | not checked (exit code 0) |
| [bevacqua/react-dragula](https://github.com/bevacqua/react-dragula) | `25c363ce48f9` | not checked (exit code 0) |
| [axios/axios](https://github.com/axios/axios) | `71c87d506567` | not checked (exit code 0) |
| [sindresorhus/ora](https://github.com/sindresorhus/ora) | `413994cb92cc` | not checked (exit code 0) |
| [modelcontextprotocol/modelcontextprotocol](https://github.com/modelcontextprotocol/modelcontextprotocol) | `024d5255eb44` | not checked (exit code 0) |
| [jenissimo/unfake.js](https://github.com/jenissimo/unfake.js) | `663686899e83` | not checked (exit code 0) |
| [zuiidea/antd-admin](https://github.com/zuiidea/antd-admin) | `4dc473ba5563` | not checked (exit code 0) |
| [dreamhunter2333/chatgpt-tarot-divination](https://github.com/dreamhunter2333/chatgpt-tarot-divination) | `44d185187d1b` | not checked (exit code 0) |
| [GoogleCloudPlatform/knowledge-catalog](https://github.com/GoogleCloudPlatform/knowledge-catalog) | `c7947f60eb8a` | not checked (exit code 0) |
| [runtipi/runtipi](https://github.com/runtipi/runtipi) | `881559aebc74` | not checked (exit code 0) |
| [OpenCut-app/OpenCut](https://github.com/OpenCut-app/OpenCut) | `e66801077856` | not checked (exit code 0) |
| [bpmn-io/bpmn-js](https://github.com/bpmn-io/bpmn-js) | `3327bcf5c823` | not checked (exit code 0) |
| [Raathigesh/fabulous](https://github.com/Raathigesh/fabulous) | `10d55a87af42` | not checked (exit code 0) |
| [sinonjs/sinon](https://github.com/sinonjs/sinon) | `617dadd2004a` | not checked (exit code 0) |
| [tailwindlabs/tailwindcss](https://github.com/tailwindlabs/tailwindcss) | `f95406ebb8d9` | not checked (exit code 0) |
| [githubdulong/Script](https://github.com/githubdulong/Script) | `edce72c33d86` | not checked (exit code 0) |
| [voidcosmos/npkill](https://github.com/voidcosmos/npkill) | `ca908483869c` | not checked (exit code 0) |
| [puppeteer/puppeteer](https://github.com/puppeteer/puppeteer) | `d1ab44e96472` | not checked (exit code 0) |
| [louislam/uptime-kuma](https://github.com/louislam/uptime-kuma) | `dcc55dcbd7ed` | not checked (exit code 0) |
| [microsoft/fast](https://github.com/microsoft/fast) | `544a7306c5a5` | not checked (exit code 0) |
| [nexu-io/codex-slides](https://github.com/nexu-io/codex-slides) | `dbc2a5992e93` | not checked (exit code 0) |
| [zulip/zulip-desktop](https://github.com/zulip/zulip-desktop) | `4a5471e96704` | not checked (exit code 0) |
| [Egonex-AI/Understand-Anything](https://github.com/Egonex-AI/Understand-Anything) | `b232f3564462` | not checked (exit code 0) |
| [adamwdraper/Numeral-js](https://github.com/adamwdraper/Numeral-js) | `7de892ffb438` | not checked (exit code 0) |
| [modelcontextprotocol/servers](https://github.com/modelcontextprotocol/servers) | `c799c8552b0f` | not checked (exit code 0) |
| [margelo/react-native-vision-camera](https://github.com/margelo/react-native-vision-camera) | `d54fc486c3a9` | not checked (exit code 0) |
| [ChatGPTNextWeb/NextChat](https://github.com/ChatGPTNextWeb/NextChat) | `1d3dc3315129` | not checked (exit code 0) |
| [taskforcesh/bullmq](https://github.com/taskforcesh/bullmq) | `fd7bf342e852` | not checked (exit code 0) |
| [pastelsky/bundlephobia](https://github.com/pastelsky/bundlephobia) | `7dd02d00611b` | not checked (exit code 0) |
| [unicity-sphere/sphere](https://github.com/unicity-sphere/sphere) | `78e8589eb3ee` | not checked (exit code 0) |
| [ntegrals/openbrowser](https://github.com/ntegrals/openbrowser) | `067fc45d649b` | not checked (exit code 0) |
| [ruanyf/webpack-demos](https://github.com/ruanyf/webpack-demos) | `3a4da6852c82` | not checked (exit code 0) |
| [Fission-AI/OpenSpec](https://github.com/Fission-AI/OpenSpec) | `f1cd852f4edc` | not checked (exit code 0) |
| [Eugeny/tabby](https://github.com/Eugeny/tabby) | `dc72f059410a` | not checked (exit code 0) |
| [ultraworkers/claw-code](https://github.com/ultraworkers/claw-code) | `52bbfccb2a15` | not checked (exit code 0) |
| [SeaQL/sea-orm](https://github.com/SeaQL/sea-orm) | `c453c64eb0a5` | not checked (exit code 0) |
| [farion1231/cc-switch](https://github.com/farion1231/cc-switch) | `1963028ee162` | not checked (exit code 0) |
| [chenxiaolong/avbroot](https://github.com/chenxiaolong/avbroot) | `7dfb91140251` | not checked (exit code 0) |
| [openai/codex](https://github.com/openai/codex) | `c7005a3d84c3` | not checked (exit code 0) |
| [pkgxdev/pkgx](https://github.com/pkgxdev/pkgx) | `e927f6e0f81e` | not checked (exit code 0) |
| [rustdesk/rustdesk](https://github.com/rustdesk/rustdesk) | `45e34a69239c` | not checked (exit code 0) |
| [funstory-ai/BabelDOC](https://github.com/funstory-ai/BabelDOC) | `dd9adc352b95` | not checked (exit code 0) |
| [lanyeeee/copymanga-downloader](https://github.com/lanyeeee/copymanga-downloader) | `9de207a90f91` | not checked (exit code 0) |
| [ki-editor/ki-editor](https://github.com/ki-editor/ki-editor) | `9c898ed4b5b1` | not checked (exit code 0) |
| [pbakaus/impeccable](https://github.com/pbakaus/impeccable) | `2fc5e1459efb` | not checked (exit code 0) |
| [H-M-H/Weylus](https://github.com/H-M-H/Weylus) | `38a01a8f8e42` | not checked (exit code 0) |
| [estuary/flow](https://github.com/estuary/flow) | `02935502ee4d` | not checked (exit code 0) |
| [tauri-apps/tauri](https://github.com/tauri-apps/tauri) | `ffe0b2167c95` | not checked (exit code 0) |
| [messense/jieba-rs](https://github.com/messense/jieba-rs) | `bac49e65b86f` | not checked (exit code 0) |
| [jely2002/youtube-dl-gui](https://github.com/jely2002/youtube-dl-gui) | `c402ee39c0ea` | not checked (exit code 0) |
| [matthiaskrgr/cargo-cache](https://github.com/matthiaskrgr/cargo-cache) | `2f4497beeab9` | not checked (exit code 0) |
| [lune-org/lune](https://github.com/lune-org/lune) | `0ea48037a3aa` | not checked (exit code 0) |
| [FyroxEngine/Fyrox](https://github.com/FyroxEngine/Fyrox) | `92b214a13cb7` | not checked (exit code 0) |
| [zed-industries/zed](https://github.com/zed-industries/zed) | `150c2aaeca87` | not checked (exit code 0) |
| [bottlerocket-os/bottlerocket](https://github.com/bottlerocket-os/bottlerocket) | `59b0684a0407` | not checked (exit code 0) |
| [astral-sh/uv](https://github.com/astral-sh/uv) | `9bf01bef71c7` | not checked (exit code 0) |
| [linebender/druid](https://github.com/linebender/druid) | `0f8b1195e4e0` | not checked (exit code 0) |
| [GaoSSR/best-claude-hud](https://github.com/GaoSSR/best-claude-hud) | `0dd174e30eaa` | not checked (exit code 0) |
| [rtk-ai/rtk](https://github.com/rtk-ai/rtk) | `97e68d5358aa` | not checked (exit code 0) |
| [loco-rs/loco](https://github.com/loco-rs/loco) | `0fce092950d4` | not checked (exit code 0) |
| [unionlabs/union](https://github.com/unionlabs/union) | `031785bb6dc6` | not checked (exit code 0) |
| [bbqsrc/cargo-ndk](https://github.com/bbqsrc/cargo-ndk) | `8cffdefbc9fc` | not checked (exit code 0) |
| [dani-garcia/vaultwarden](https://github.com/dani-garcia/vaultwarden) | `dbd7829ed140` | not checked (exit code 0) |
| [skymanbp/autoshade](https://github.com/skymanbp/autoshade) | `3e200af5e88b` | not checked (exit code 0) |
| [BurntSushi/ripgrep](https://github.com/BurntSushi/ripgrep) | `3e85c6c148fd` | not checked (exit code 0) |
| [humblepenguinn/envio](https://github.com/humblepenguinn/envio) | `c5e3463644cb` | not checked (exit code 0) |
| [ccfddl/ccf-deadlines](https://github.com/ccfddl/ccf-deadlines) | `9bc33889e2f4` | not checked (exit code 0) |
| [image-rs/imageproc](https://github.com/image-rs/imageproc) | `e825693df992` | not checked (exit code 0) |
| [openinterpreter/openinterpreter](https://github.com/openinterpreter/openinterpreter) | `520887a24c38` | not checked (exit code 0) |
| [qarmin/szyszka](https://github.com/qarmin/szyszka) | `cd1ed2cb375a` | not checked (exit code 0) |
| [alacritty/alacritty](https://github.com/alacritty/alacritty) | `791efff6d74c` | not checked (exit code 0) |
| [paradedb/paradedb](https://github.com/paradedb/paradedb) | `da0ea4461040` | not checked (exit code 0) |
| [winnow-rs/winnow](https://github.com/winnow-rs/winnow) | `4c5941702d96` | not checked (exit code 0) |
| [jpochyla/psst](https://github.com/jpochyla/psst) | `40024e23b3df` | not checked (exit code 0) |
| [k06a/macpow](https://github.com/k06a/macpow) | `696de22d87ac` | not checked (exit code 0) |
| [databendlabs/databend](https://github.com/databendlabs/databend) | `85d49ed98003` | not checked (exit code 0) |
| [apollographql/router](https://github.com/apollographql/router) | `110f7694b7d5` | not checked (exit code 0) |
| [tw93/Pake](https://github.com/tw93/Pake) | `fbba237182ed` | not checked (exit code 0) |
| [1Password/arboard](https://github.com/1Password/arboard) | `538073486463` | not checked (exit code 0) |
| [sharkdp/bat](https://github.com/sharkdp/bat) | `72505e4555dc` | not checked (exit code 0) |
| [omerbenamram/evtx](https://github.com/omerbenamram/evtx) | `5d0a82b7b5a8` | not checked (exit code 0) |
| [FuelLabs/sway](https://github.com/FuelLabs/sway) | `2ce2b31118ef` | not checked (exit code 0) |
| [actix/actix](https://github.com/actix/actix) | `4fed9792ae78` | not checked (exit code 0) |
| [torrentplayer/torrentplayer](https://github.com/torrentplayer/torrentplayer) | `a4533bc6a5df` | not checked (exit code 0) |
| [starship/starship](https://github.com/starship/starship) | `064b6f20752a` | not checked (exit code 0) |
| [storytold/effectcraft](https://github.com/storytold/effectcraft) | `bfe6878d6535` | not checked (exit code 0) |
| [superradcompany/microsandbox](https://github.com/superradcompany/microsandbox) | `ab152d65e1c2` | not checked (exit code 0) |
| [wasm-bindgen/wasm-bindgen](https://github.com/wasm-bindgen/wasm-bindgen) | `c8ddc95c888c` | not checked (exit code 0) |
| [LLukas22/Jellyswarrm](https://github.com/LLukas22/Jellyswarrm) | `585f91637207` | not checked (exit code 0) |
| [typst/typst](https://github.com/typst/typst) | `1e62e68e9bdd` | not checked (exit code 0) |
| [kata-containers/kata-containers](https://github.com/kata-containers/kata-containers) | `620fcb59449b` | not checked (exit code 0) |
| [EpicGames/lore](https://github.com/EpicGames/lore) | `2219b7ef848c` | not checked (exit code 0) |
| [crocuda/pipelight](https://github.com/crocuda/pipelight) | `478d67baa8d1` | not checked (exit code 0) |
| [FuelLabs/fuel-core](https://github.com/FuelLabs/fuel-core) | `8bd82d4d1ff4` | not checked (exit code 0) |
| [spacejam/sled](https://github.com/spacejam/sled) | `e449d17111f4` | not checked (exit code 0) |
| [bytestring-net/bevy_lunex](https://github.com/bytestring-net/bevy_lunex) | `15fdc857d938` | not checked (exit code 0) |
| [Morganamilo/paru](https://github.com/Morganamilo/paru) | `df7d6d78318d` | not checked (exit code 0) |
| [yuxino/Mimi](https://github.com/yuxino/Mimi) | `f78b257f43c3` | not checked (exit code 0) |
| [vercel-labs/agent-browser](https://github.com/vercel-labs/agent-browser) | `3f43a2affd99` | not checked (exit code 0) |
| [pydantic/monty](https://github.com/pydantic/monty) | `a96e6bd72a0f` | not checked (exit code 0) |
| [mfontanini/presenterm](https://github.com/mfontanini/presenterm) | `aa667f91352e` | not checked (exit code 0) |
| [j178/prek](https://github.com/j178/prek) | `4ba8189c4c90` | not checked (exit code 0) |
| [rust-num/num-traits](https://github.com/rust-num/num-traits) | `1166177ec398` | not checked (exit code 0) |
| [clojure-rs/ClojureRS](https://github.com/clojure-rs/ClojureRS) | `cb64b4340954` | not checked (exit code 0) |
| [vi/websocat](https://github.com/vi/websocat) | `c8d9185087cf` | not checked (exit code 0) |
| [sharkdp/fd](https://github.com/sharkdp/fd) | `2e8648f10fe5` | not checked (exit code 0) |
| [crossbeam-rs/crossbeam](https://github.com/crossbeam-rs/crossbeam) | `81ff7fe69e8c` | not checked (exit code 0) |
| [tower-rs/tower-http](https://github.com/tower-rs/tower-http) | `8569ec8b99f6` | not checked (exit code 0) |
| [RustCrypto/AEADs](https://github.com/RustCrypto/AEADs) | `1ad331608610` | not checked (exit code 0) |
| [Leafwing-Studios/leafwing-input-manager](https://github.com/Leafwing-Studios/leafwing-input-manager) | `d07faab19380` | not checked (exit code 0) |
| [FuelLabs/fuels-rs](https://github.com/FuelLabs/fuels-rs) | `f5191b6aab3d` | not checked (exit code 0) |
| [Nazariglez/notan](https://github.com/Nazariglez/notan) | `385e22a730ad` | not checked (exit code 0) |
| [unicity-aos/aos-ce](https://github.com/unicity-aos/aos-ce) | `6e4e8ec147ea` | not checked (exit code 0) |
| [anza-xyz/pinocchio](https://github.com/anza-xyz/pinocchio) | `b45dd2a98e34` | not checked (exit code 0) |
| [pop-os/libcosmic](https://github.com/pop-os/libcosmic) | `009fb9d4138f` | not checked (exit code 0) |
| [neon-bindings/neon](https://github.com/neon-bindings/neon) | `452108e000b7` | not checked (exit code 0) |
| [RoaringBitmap/roaring-rs](https://github.com/RoaringBitmap/roaring-rs) | `fe8ac700d371` | not checked (exit code 0) |
| [Ruddle/Fomos](https://github.com/Ruddle/Fomos) | `336be2d5bb27` | not checked (exit code 0) |
| [fwdai/rowel](https://github.com/fwdai/rowel) | `f1363a8652fa` | not checked (exit code 0) |
| [cjpais/Handy](https://github.com/cjpais/Handy) | `792625e9c506` | not checked (exit code 0) |
| [cross-rs/cross](https://github.com/cross-rs/cross) | `a9301e91f72b` | not checked (exit code 0) |
| [pls-rs/pls](https://github.com/pls-rs/pls) | `26ce12ebbd8c` | not checked (exit code 0) |
| [AlexsJones/llmfit](https://github.com/AlexsJones/llmfit) | `3e7a8fc4215a` | not checked (exit code 0) |
| [zerobrewhq/zerobrew](https://github.com/zerobrewhq/zerobrew) | `cb288c08ccfd` | not checked (exit code 0) |
| [paperclip-rs/paperclip](https://github.com/paperclip-rs/paperclip) | `8d8f0c6b0772` | not checked (exit code 0) |
| [ck-zhang/reddix](https://github.com/ck-zhang/reddix) | `e2df2f48d583` | not checked (exit code 0) |
| [fujiapple852/trippy](https://github.com/fujiapple852/trippy) | `938605ba3462` | not checked (exit code 0) |
| [alloy-rs/core](https://github.com/alloy-rs/core) | `e81d93ccc17e` | not checked (exit code 0) |
| [napi-rs/napi-rs](https://github.com/napi-rs/napi-rs) | `fe23eb08a52e` | not checked (exit code 0) |
| [jeremychone/rust-genai](https://github.com/jeremychone/rust-genai) | `8faa1a4d5240` | not checked (exit code 0) |
| [tokio-rs/axum](https://github.com/tokio-rs/axum) | `8d8944e6db1a` | not checked (exit code 0) |
| [rust-lang/rustup](https://github.com/rust-lang/rustup) | `7747d0cd242b` | not checked (exit code 0) |
| [actix/actix-web](https://github.com/actix/actix-web) | `91254d42921c` | not checked (exit code 0) |
| [tokio-rs/tracing](https://github.com/tokio-rs/tracing) | `8d4d4d6ceaba` | not checked (exit code 0) |
| [coollabsio/coolify](https://github.com/coollabsio/coolify) | `9f2c812bd421` | PASS (exit code 0) |
| [kanboard/kanboard](https://github.com/kanboard/kanboard) | `c04dc0a2b5d6` | PASS (exit code 0) |
| [bobthecow/psysh](https://github.com/bobthecow/psysh) | `64b18aa0d5f8` | PASS (exit code 0) |
| [laravel/framework](https://github.com/laravel/framework) | `321caf77d6c0` | PASS (exit code 0) |
| [googleapis/google-api-php-client](https://github.com/googleapis/google-api-php-client) | `d063284a621f` | PASS (exit code 0) |
| [symfony/console](https://github.com/symfony/console) | `ea1860277087` | PASS (exit code 0) |
| [nuxsmin/sysPass](https://github.com/nuxsmin/sysPass) | `9f204f1150ae` | PASS (exit code 0) |
| [symfony/symfony](https://github.com/symfony/symfony) | `922264783668` | PASS (exit code 0) |
| [doctrine/dbal](https://github.com/doctrine/dbal) | `733584dee067` | PASS (exit code 0) |
| [composer/composer](https://github.com/composer/composer) | `a52d230b3a12` | PASS (exit code 0) |
| [pterodactyl/panel](https://github.com/pterodactyl/panel) | `60a100158158` | PASS (exit code 0) |
| [SolidInvoice/SolidInvoice](https://github.com/SolidInvoice/SolidInvoice) | `8d5227f52794` | PASS (exit code 0) |
| [monicahq/monica](https://github.com/monicahq/monica) | `189cd02eff4c` | PASS (exit code 0) |
| [firefly-iii/firefly-iii](https://github.com/firefly-iii/firefly-iii) | `3bba58800a08` | PASS (exit code 0) |
| [krayin/laravel-crm](https://github.com/krayin/laravel-crm) | `64ef70505c5d` | PASS (exit code 0) |
| [dingo/api](https://github.com/dingo/api) | `42b6afa6e20a` | PASS (exit code 0) |
| [livewire/livewire](https://github.com/livewire/livewire) | `0b8f03c9b7f5` | PASS (exit code 0) |
| [RSS-Bridge/rss-bridge](https://github.com/RSS-Bridge/rss-bridge) | `beb20b0fd086` | PASS (exit code 0) |
| [guzzle/guzzle](https://github.com/guzzle/guzzle) | `ba6574fd975a` | PASS (exit code 0) |
| [phpDocumentor/ReflectionDocBlock](https://github.com/phpDocumentor/ReflectionDocBlock) | `4c7c7b1561dd` | PASS (exit code 0) |
| [PHPMailer/PHPMailer](https://github.com/PHPMailer/PHPMailer) | `a3689ab9ab48` | PASS (exit code 0) |
| [PrestaShop/PrestaShop](https://github.com/PrestaShop/PrestaShop) | `9248ef7e76fb` | PASS (exit code 0) |
| [DesignPatternsPHP/DesignPatternsPHP](https://github.com/DesignPatternsPHP/DesignPatternsPHP) | `54254e0f2a59` | PASS (exit code 0) |
| [matomo-org/matomo](https://github.com/matomo-org/matomo) | `bcc0f7b0a591` | PASS (exit code 0) |
| [solidtime-io/solidtime](https://github.com/solidtime-io/solidtime) | `ec74a1d841c7` | PASS (exit code 0) |
| [phpDocumentor/TypeResolver](https://github.com/phpDocumentor/TypeResolver) | `dbe2133bb23e` | PASS (exit code 0) |
| [TasmoAdmin/TasmoAdmin](https://github.com/TasmoAdmin/TasmoAdmin) | `b378d7f85b6d` | PASS (exit code 0) |
| [Seldaek/monolog](https://github.com/Seldaek/monolog) | `6d4cf3a1199b` | PASS (exit code 0) |
| [sebastianbergmann/phpunit](https://github.com/sebastianbergmann/phpunit) | `04eb84520c95` | PASS (exit code 0) |
| [fruitcake/laravel-debugbar](https://github.com/fruitcake/laravel-debugbar) | `033b34a64489` | PASS (exit code 0) |
| [sebastianbergmann/php-code-coverage](https://github.com/sebastianbergmann/php-code-coverage) | `d1932d4a2759` | PASS (exit code 0) |
| [ellite/Wallos](https://github.com/ellite/Wallos) | `6e43a0d81997` | PASS (exit code 0) |
| [FTXInfotech/laravel-adminpanel](https://github.com/FTXInfotech/laravel-adminpanel) | `35b45f461dd3` | PASS (exit code 0) |
| [bcit-ci/CodeIgniter](https://github.com/bcit-ci/CodeIgniter) | `3658d731eaab` | PASS (exit code 0) |
| [nikic/PHP-Parser](https://github.com/nikic/PHP-Parser) | `24c72b4d8413` | PASS (exit code 0) |
| [owncloud/core](https://github.com/owncloud/core) | `cc614bf702cc` | PASS (exit code 0) |
| [commerceguys/addressing](https://github.com/commerceguys/addressing) | `390ebd12f93c` | PASS (exit code 0) |
| [koel/koel](https://github.com/koel/koel) | `eae22b1a9670` | PASS (exit code 0) |
| [cakephp/cakephp](https://github.com/cakephp/cakephp) | `0c1cc741b529` | PASS (exit code 0) |
| [aimeos/aimeos-laravel](https://github.com/aimeos/aimeos-laravel) | `2e0f31528212` | PASS (exit code 0) |
| [briannesbitt/Carbon](https://github.com/briannesbitt/Carbon) | `4c5056ed90f6` | PASS (exit code 0) |
| [symfony/http-foundation](https://github.com/symfony/http-foundation) | `92dbc703438a` | PASS (exit code 0) |
| [Sylius/Sylius](https://github.com/Sylius/Sylius) | `7a0a593e8da4` | PASS (exit code 0) |
| [getgrav/grav](https://github.com/getgrav/grav) | `190ad5899be4` | PASS (exit code 0) |
| [swlib/saber](https://github.com/swlib/saber) | `4bfa9d8d735a` | PASS (exit code 0) |
| [phpspec/prophecy](https://github.com/phpspec/prophecy) | `09c2e5949d67` | PASS (exit code 0) |
| [grokability/snipe-it](https://github.com/grokability/snipe-it) | `8986cbdbffb9` | PASS (exit code 0) |
| [barryvdh/laravel-ide-helper](https://github.com/barryvdh/laravel-ide-helper) | `66f7ec11122b` | PASS (exit code 0) |
| [crater-invoice-inc/crater](https://github.com/crater-invoice-inc/crater) | `05d5ce26fdd8` | PASS (exit code 0) |
| [osgochina/swoole-crontab](https://github.com/osgochina/swoole-crontab) | `c8a18887c215` | PASS (exit code 0) |
| [opencart/opencart](https://github.com/opencart/opencart) | `3ff81361a721` | PASS (exit code 0) |
| [zdhxiong/mdclub](https://github.com/zdhxiong/mdclub) | `f5b1fa905de8` | PASS (exit code 0) |
| [Intervention/image](https://github.com/Intervention/image) | `7d8ef63ee953` | PASS (exit code 0) |
| [symfony/http-kernel](https://github.com/symfony/http-kernel) | `c3830ca6154b` | PASS (exit code 0) |
| [Las-Fuerzas-Del-Cielo/Sistema-Anti-Fraude-Electoral](https://github.com/Las-Fuerzas-Del-Cielo/Sistema-Anti-Fraude-Electoral) | `051da907b8ae` | PASS (exit code 0) |
| [phpstan/phpstan](https://github.com/phpstan/phpstan) | `b3ba28f5d1de` | PASS (exit code 0) |
| [fightbulc/moment.php](https://github.com/fightbulc/moment.php) | `2aa67d3b0e3f` | PASS (exit code 0) |
| [digininja/DVWA](https://github.com/digininja/DVWA) | `502ac150ce37` | PASS (exit code 0) |
| [tedious/Stash](https://github.com/tedious/Stash) | `39c426ed180f` | PASS (exit code 0) |
| [PHPOffice/PhpSpreadsheet](https://github.com/PHPOffice/PhpSpreadsheet) | `d7fb3e9505e2` | PASS (exit code 0) |
| [phpmyadmin/phpmyadmin](https://github.com/phpmyadmin/phpmyadmin) | `8d3a2d5ddef2` | PASS (exit code 0) |
| [pdepend/pdepend](https://github.com/pdepend/pdepend) | `934ebec1f1ed` | PASS (exit code 0) |
| [vrana/adminer](https://github.com/vrana/adminer) | `ffb07d20f08a` | PASS (exit code 0) |
| [thephpleague/flysystem](https://github.com/thephpleague/flysystem) | `12930254888f` | PASS (exit code 0) |
| [PHP-CS-Fixer/PHP-CS-Fixer](https://github.com/PHP-CS-Fixer/PHP-CS-Fixer) | `511285399374` | PASS (exit code 0) |
| [web-token/jwt-framework](https://github.com/web-token/jwt-framework) | `024031b36eb1` | PASS (exit code 0) |
| [filp/whoops](https://github.com/filp/whoops) | `d5480d53f100` | PASS (exit code 0) |
| [symfony/polyfill-mbstring](https://github.com/symfony/polyfill-mbstring) | `122889ed24dc` | PASS (exit code 0) |
| [CodepadME/laravel-tricks](https://github.com/CodepadME/laravel-tricks) | `2f401473f199` | PASS (exit code 0) |
| [wallabag/wallabag](https://github.com/wallabag/wallabag) | `3db73d0ba254` | PASS (exit code 0) |
| [predis/predis](https://github.com/predis/predis) | `2fb877b77577` | PASS (exit code 0) |
| [mlazarov/supervisord-monitor](https://github.com/mlazarov/supervisord-monitor) | `6b0f3577fd86` | PASS (exit code 0) |
| [spatie/laravel-permission](https://github.com/spatie/laravel-permission) | `753b6fbda5ff` | PASS (exit code 0) |
| [pgrimaud/instagram-user-feed](https://github.com/pgrimaud/instagram-user-feed) | `8e39f0f3f6ba` | PASS (exit code 0) |
| [HaschekSolutions/pictshare](https://github.com/HaschekSolutions/pictshare) | `05426aab1f8b` | PASS (exit code 0) |
| [SpartnerNL/Laravel-Excel](https://github.com/SpartnerNL/Laravel-Excel) | `ba07e2d82e38` | PASS (exit code 0) |
| [phparkitect/arkitect](https://github.com/phparkitect/arkitect) | `ed8d635e4741` | PASS (exit code 0) |
| [ramsey/uuid](https://github.com/ramsey/uuid) | `7a16331da5bb` | PASS (exit code 0) |
| [typecho/typecho](https://github.com/typecho/typecho) | `1e53c04e1ef9` | PASS (exit code 0) |
| [atymic/twitter](https://github.com/atymic/twitter) | `bc0dd97f8c67` | PASS (exit code 0) |
| [aureuserp/aureuserp](https://github.com/aureuserp/aureuserp) | `34bf04cb4c46` | PASS (exit code 0) |
| [phacility/phabricator](https://github.com/phacility/phabricator) | `c64f9e461965` | PASS (exit code 0) |
| [PHPOffice/PHPWord](https://github.com/PHPOffice/PHPWord) | `63339365b9b0` | PASS (exit code 0) |
| [AdvancedCustomFields/acf](https://github.com/AdvancedCustomFields/acf) | `80cf0c9f0c4d` | PASS (exit code 0) |
| [Leantime/leantime](https://github.com/Leantime/leantime) | `2b749836c96b` | PASS (exit code 0) |
| [pestphp/pest](https://github.com/pestphp/pest) | `8d004b80d751` | PASS (exit code 0) |
| [WINBIGFOX/TimeScribe](https://github.com/WINBIGFOX/TimeScribe) | `dfa6ed507a35` | PASS (exit code 0) |
| [investbrainapp/investbrain](https://github.com/investbrainapp/investbrain) | `48ff78af4ef9` | PASS (exit code 0) |
| [dompdf/dompdf](https://github.com/dompdf/dompdf) | `0b4d9ef5c008` | PASS (exit code 0) |
| [octobercms/october](https://github.com/octobercms/october) | `84ddc71413b5` | PASS (exit code 0) |
| [roundcube/roundcubemail](https://github.com/roundcube/roundcubemail) | `b8f1e741f983` | PASS (exit code 0) |
| [libretime/libretime](https://github.com/libretime/libretime) | `97290cf3a340` | PASS (exit code 0) |
| [z-song/laravel-admin](https://github.com/z-song/laravel-admin) | `67c441eb78ec` | PASS (exit code 0) |
| [laramint/laravel-brain](https://github.com/laramint/laravel-brain) | `07df09a40269` | PASS (exit code 0) |
| [nextcloud/all-in-one](https://github.com/nextcloud/all-in-one) | `5446eb3eb4f0` | PASS (exit code 0) |
| [open-telemetry/opentelemetry-php](https://github.com/open-telemetry/opentelemetry-php) | `241b4724a91d` | PASS (exit code 0) |
| [anonaddy/anonaddy](https://github.com/anonaddy/anonaddy) | `6a6fcc063ee6` | PASS (exit code 0) |
| [vanilophp/framework](https://github.com/vanilophp/framework) | `770ed17366eb` | PASS (exit code 0) |
| [Codeception/Codeception](https://github.com/Codeception/Codeception) | `87a32e4f3a97` | PASS (exit code 0) |
| [webonyx/graphql-php](https://github.com/webonyx/graphql-php) | `f7e30ebc7157` | PASS (exit code 0) |
| [flutter/flutter](https://github.com/flutter/flutter) | `43150a886d38` | PASS (exit code 0) |
| [firebase/flutterfire](https://github.com/firebase/flutterfire) | `1e500b3a39ae` | PASS (exit code 0) |
| [AppFlowy-IO/AppFlowy](https://github.com/AppFlowy-IO/AppFlowy) | `8fcee27d9bd9` | PASS (exit code 0) |
| [ABausG/home_widget](https://github.com/ABausG/home_widget) | `eeced9098511` | PASS (exit code 0) |
| [chen08209/FlClash](https://github.com/chen08209/FlClash) | `deba70d80d2a` | PASS (exit code 0) |
| [lollipopkit/flutter_server_box](https://github.com/lollipopkit/flutter_server_box) | `fa7941a0b3d4` | PASS (exit code 0) |
| [namanshergill/diohub](https://github.com/namanshergill/diohub) | `246002f81e50` | PASS (exit code 0) |
| [brianegan/flutter_architecture_samples](https://github.com/brianegan/flutter_architecture_samples) | `d898d1329e04` | PASS (exit code 0) |
| [Predidit/Kazumi](https://github.com/Predidit/Kazumi) | `889555ad44a3` | PASS (exit code 0) |
| [simplezhli/flutter_deer](https://github.com/simplezhli/flutter_deer) | `7b86fd00560c` | PASS (exit code 0) |
| [Davies-K/Taskez](https://github.com/Davies-K/Taskez) | `0b9b7b468110` | PASS (exit code 0) |
| [Sle2p/AniCh](https://github.com/Sle2p/AniCh) | `c5729a28af23` | PASS (exit code 0) |
| [OpenStrap/edge](https://github.com/OpenStrap/edge) | `a2d76654b16d` | PASS (exit code 0) |
| [ComicSparks/pikapika](https://github.com/ComicSparks/pikapika) | `fa3605e3128a` | PASS (exit code 0) |
| [alibaba/flutter-go](https://github.com/alibaba/flutter-go) | `a41b2124278e` | PASS (exit code 0) |
| [nightmare-space/any_share](https://github.com/nightmare-space/any_share) | `b9c067b1668b` | PASS (exit code 0) |
| [ImranR98/Obtainium](https://github.com/ImranR98/Obtainium) | `c570dccb097e` | PASS (exit code 0) |
| [alibaba/fish-redux](https://github.com/alibaba/fish-redux) | `40b853bfa084` | PASS (exit code 0) |
| [yako-dev/flutter-settings-ui](https://github.com/yako-dev/flutter-settings-ui) | `6b1599310647` | PASS (exit code 0) |
| [getlantern/lantern](https://github.com/getlantern/lantern) | `cda7d8ebfcaf` | PASS (exit code 0) |
| [sunarya-thito/shadcn_flutter](https://github.com/sunarya-thito/shadcn_flutter) | `611caafcdfa0` | PASS (exit code 0) |
| [xiaoyaocz/dart_simple_live](https://github.com/xiaoyaocz/dart_simple_live) | `ba828e6783b1` | PASS (exit code 0) |
| [UnboundTechCo/defyxVPN](https://github.com/UnboundTechCo/defyxVPN) | `662fd3795642` | PASS (exit code 0) |
| [bagisto/opensource-ecommerce-mobile-app](https://github.com/bagisto/opensource-ecommerce-mobile-app) | `d2b758a777bc` | PASS (exit code 0) |
| [dart-lang/pub-dev](https://github.com/dart-lang/pub-dev) | `a6b664df3b74` | PASS (exit code 0) |
| [CarGuo/gsy_github_app_flutter](https://github.com/CarGuo/gsy_github_app_flutter) | `f5e6565a60be` | PASS (exit code 0) |
| [wanghongenpin/proxypin](https://github.com/wanghongenpin/proxypin) | `2d13a0a1a01a` | PASS (exit code 0) |
| [2d-inc/HistoryOfEverything](https://github.com/2d-inc/HistoryOfEverything) | `1864cfb7f2e6` | PASS (exit code 0) |
| [Notsfsssf/pixez-flutter](https://github.com/Notsfsssf/pixez-flutter) | `7db05ce25f09` | PASS (exit code 0) |
| [cfug/dio](https://github.com/cfug/dio) | `f1bef462289b` | PASS (exit code 0) |
| [samarthagarwal/FlutterScreens](https://github.com/samarthagarwal/FlutterScreens) | `8afc1abba2be` | PASS (exit code 0) |
| [ubuntu/app-center](https://github.com/ubuntu/app-center) | `b343e7338e18` | PASS (exit code 0) |
| [felangel/bloc](https://github.com/felangel/bloc) | `3a123e219e9e` | PASS (exit code 0) |
| [Canardoux/flutter_sound](https://github.com/Canardoux/flutter_sound) | `abb8aac12838` | PASS (exit code 0) |
| [flutterchina/flukit](https://github.com/flutterchina/flukit) | `862e033c33f1` | PASS (exit code 0) |
| [jonataslaw/getx](https://github.com/jonataslaw/getx) | `a294d2fbfc65` | PASS (exit code 0) |
| [jiangtian616/JHenTai](https://github.com/jiangtian616/JHenTai) | `f6996bb9ef6f` | PASS (exit code 0) |
| [flame-engine/flame](https://github.com/flame-engine/flame) | `28425cc29dc3` | PASS (exit code 0) |
| [miru-project/miru-app](https://github.com/miru-project/miru-app) | `8599d0dbfbb1` | PASS (exit code 0) |
| [KaringX/clashmi](https://github.com/KaringX/clashmi) | `d5dbd5090949` | PASS (exit code 0) |
| [Sky24n/flutter_wanandroid](https://github.com/Sky24n/flutter_wanandroid) | `51061b34a492` | PASS (exit code 0) |
| [StacDev/stac](https://github.com/StacDev/stac) | `45073378a971` | PASS (exit code 0) |
| [ComicSparks/jasmine](https://github.com/ComicSparks/jasmine) | `3e2d53fd6bb9` | PASS (exit code 0) |
| [mirarr-app/network-checker](https://github.com/mirarr-app/network-checker) | `d450fdc5e355` | PASS (exit code 0) |
| [btwld/fvm](https://github.com/btwld/fvm) | `6d8104b334aa` | PASS (exit code 0) |
| [RivaanRanawat/instagram-flutter-clone](https://github.com/RivaanRanawat/instagram-flutter-clone) | `b43f9c7871d4` | PASS (exit code 0) |
| [liuchuancong/pure_live_TV](https://github.com/liuchuancong/pure_live_TV) | `6a1186630b41` | PASS (exit code 0) |
| [4seer/openflutterecommerceapp](https://github.com/4seer/openflutterecommerceapp) | `92496f69f280` | PASS (exit code 0) |
| [jesusrp98/spacex-go](https://github.com/jesusrp98/spacex-go) | `e797faead941` | PASS (exit code 0) |
| [rrousselGit/provider](https://github.com/rrousselGit/provider) | `3ed4c6d6b170` | PASS (exit code 0) |
| [appshubcc/Bettbox](https://github.com/appshubcc/Bettbox) | `2193159511eb` | PASS (exit code 0) |
| [appditto/natrium_wallet_flutter](https://github.com/appditto/natrium_wallet_flutter) | `814c26f6106a` | PASS (exit code 0) |
| [Regncreative/PulseDiagnostics](https://github.com/Regncreative/PulseDiagnostics) | `682a3487328b` | PASS (exit code 0) |
| [echo-loop/Echo-Loop](https://github.com/echo-loop/Echo-Loop) | `cb9414be7e8b` | PASS (exit code 0) |
| [pawlik92/flutter_whirlpool](https://github.com/pawlik92/flutter_whirlpool) | `fbf821caed38` | PASS (exit code 0) |
| [bepass-org/oblivion](https://github.com/bepass-org/oblivion) | `bd8d2ac0659a` | PASS (exit code 0) |
| [Tencent/mxflutter](https://github.com/Tencent/mxflutter) | `4ef8373a19ad` | PASS (exit code 0) |
| [harmonoid/harmonoid](https://github.com/harmonoid/harmonoid) | `ae3099f9da8e` | PASS (exit code 0) |
| [ionicfirebaseapp/getwidget](https://github.com/ionicfirebaseapp/getwidget) | `2bcf1e05d258` | PASS (exit code 0) |
| [aaronoe/FlutterCinematic](https://github.com/aaronoe/FlutterCinematic) | `3929f7052eba` | PASS (exit code 0) |
| [Chevey339/kelivo](https://github.com/Chevey339/kelivo) | `69144d443e53` | PASS (exit code 0) |
| [hacktons/convex_bottom_bar](https://github.com/hacktons/convex_bottom_bar) | `203d8e505152` | PASS (exit code 0) |
| [sdegenaar/liquid_glass_widgets](https://github.com/sdegenaar/liquid_glass_widgets) | `632dd2c1f02d` | PASS (exit code 0) |
| [mhmzdev/the-holy-quran-app](https://github.com/mhmzdev/the-holy-quran-app) | `33edb9039b24` | PASS (exit code 0) |
| [hamaluik/timecop](https://github.com/hamaluik/timecop) | `7f81590ff800` | PASS (exit code 0) |
| [gskinnerTeam/flutter-wonderous-app](https://github.com/gskinnerTeam/flutter-wonderous-app) | `30ccc36a2762` | PASS (exit code 0) |
| [bp74/StageXL](https://github.com/bp74/StageXL) | `1d1c4cbd8749` | PASS (exit code 0) |
| [gokadzev/Musify](https://github.com/gokadzev/Musify) | `9ef2891d43af` | PASS (exit code 0) |
| [mirarr-app/mirarr](https://github.com/mirarr-app/mirarr) | `b7f8ae0a916b` | PASS (exit code 0) |
| [guilherme-v/flutter-clean-architecture-example](https://github.com/guilherme-v/flutter-clean-architecture-example) | `9d506dcf58c7` | PASS (exit code 0) |
| [GitJournal/GitJournal](https://github.com/GitJournal/GitJournal) | `c8a67e098db0` | PASS (exit code 0) |
| [YuanDevTeam/OneXray](https://github.com/YuanDevTeam/OneXray) | `9ecde06d61f5` | PASS (exit code 0) |
| [sass/dart-sass](https://github.com/sass/dart-sass) | `1bb305d1b424` | PASS (exit code 0) |
| [avdept/JellyBoxPlayer](https://github.com/avdept/JellyBoxPlayer) | `8cf5e8601504` | PASS (exit code 0) |
| [TheAlphamerc/flutter_twitter_clone](https://github.com/TheAlphamerc/flutter_twitter_clone) | `9e8defdebefa` | PASS (exit code 0) |
| [ryanheise/audio_service](https://github.com/ryanheise/audio_service) | `da405ddd0784` | PASS (exit code 0) |
| [bostrot/wslmanager](https://github.com/bostrot/wslmanager) | `77e5e6d83e2b` | PASS (exit code 0) |
| [xuelongqy/flutter_easy_refresh](https://github.com/xuelongqy/flutter_easy_refresh) | `dcdbb8143e12` | PASS (exit code 0) |
| [Sky24n/GreenTravel](https://github.com/Sky24n/GreenTravel) | `1fa8ef511dd9` | PASS (exit code 0) |
| [isar/isar](https://github.com/isar/isar) | `713001bf1615` | PASS (exit code 0) |
| [dart-lang/build](https://github.com/dart-lang/build) | `0596d4da48f0` | PASS (exit code 0) |
| [akaMrNagar/Mindful](https://github.com/akaMrNagar/Mindful) | `b6eb68d50046` | PASS (exit code 0) |
| [gskinnerTeam/flutter-folio](https://github.com/gskinnerTeam/flutter-folio) | `be0cfa2fa54a` | PASS (exit code 0) |
| [tekartik/sembast.dart](https://github.com/tekartik/sembast.dart) | `013e3a7a0f2d` | PASS (exit code 0) |
| [pichillilorenzo/flutter_inappwebview](https://github.com/pichillilorenzo/flutter_inappwebview) | `17527cae5a33` | PASS (exit code 0) |
| [cddqssc/Caption-Trans](https://github.com/cddqssc/Caption-Trans) | `250391a81d73` | PASS (exit code 0) |
| [HTWMedia/HTV](https://github.com/HTWMedia/HTV) | `ba60d211274c` | PASS (exit code 0) |
| [roughike/inKino](https://github.com/roughike/inKino) | `d406a23c3b57` | PASS (exit code 0) |
| [Tarikul711/flutter-ecommerce](https://github.com/Tarikul711/flutter-ecommerce) | `99088b3fcc0c` | PASS (exit code 0) |
| [best-flutter/flutter_swiper](https://github.com/best-flutter/flutter_swiper) | `71eb23671d46` | PASS (exit code 0) |
| [Tkko/Flutter_Pinput](https://github.com/Tkko/Flutter_Pinput) | `c1b4f881b167` | PASS (exit code 0) |
| [GhostenEditor/Ghosten-Player](https://github.com/GhostenEditor/Ghosten-Player) | `8c4fc325c2f8` | PASS (exit code 0) |
| [ReactiveX/rxdart](https://github.com/ReactiveX/rxdart) | `d1f3ba64f716` | PASS (exit code 0) |
| [kangpeiqin/bilivideo_down](https://github.com/kangpeiqin/bilivideo_down) | `15848a641229` | PASS (exit code 0) |
| [Hyper-Beast/BiliTV](https://github.com/Hyper-Beast/BiliTV) | `01d324a717a7` | PASS (exit code 0) |
| [GimelStudio/GimelStudio](https://github.com/GimelStudio/GimelStudio) | `d2b27d6e0565` | PASS (exit code 0) |
| [memex-lab/memex](https://github.com/memex-lab/memex) | `38890fd68741` | PASS (exit code 0) |
| [simolus3/drift](https://github.com/simolus3/drift) | `ec871b612175` | PASS (exit code 0) |
| [iebb/mithka](https://github.com/iebb/mithka) | `8ef26bf3477d` | PASS (exit code 0) |
| [breeze-project-org/Breeze](https://github.com/breeze-project-org/Breeze) | `e08948f04c51` | PASS (exit code 0) |
| [open-mmlab/mmsegmentation](https://github.com/open-mmlab/mmsegmentation) | `b040e147adfa` | PASS (exit code 0) |
| [google-deepmind/sonnet](https://github.com/google-deepmind/sonnet) | `1c3b3e4dad22` | PASS (exit code 0) |
| [ruotianluo/self-critical.pytorch](https://github.com/ruotianluo/self-critical.pytorch) | `4c48a3304932` | PASS (exit code 0) |
| [huggingface/accelerate](https://github.com/huggingface/accelerate) | `bcc1fe6c8a53` | PASS (exit code 0) |
| [Ekultek/Zeus-Scanner](https://github.com/Ekultek/Zeus-Scanner) | `21b875630623` | PASS (exit code 0) |
| [awslabs/mcp](https://github.com/awslabs/mcp) | `a760620171c1` | PASS (exit code 0) |
| [baidu/DDParser](https://github.com/baidu/DDParser) | `144c09bd058c` | PASS (exit code 0) |
| [yt-dlp/yt-dlp](https://github.com/yt-dlp/yt-dlp) | `da452a569fb3` | PASS (exit code 0) |
| [anthropics/skills](https://github.com/anthropics/skills) | `e4bb5d960d87` | PASS (exit code 0) |
| [scofield7419/Video-of-Thought](https://github.com/scofield7419/Video-of-Thought) | `30646b91f3ff` | PASS (exit code 0) |
| [microsoft/markitdown](https://github.com/microsoft/markitdown) | `ed178952a667` | PASS (exit code 0) |
| [keras-team/keras-hub](https://github.com/keras-team/keras-hub) | `ccd21ed0bb8e` | PASS (exit code 0) |
| [boto/boto3](https://github.com/boto/boto3) | `52040c72bf13` | PASS (exit code 0) |
| [MichalGeyer/plug-and-play](https://github.com/MichalGeyer/plug-and-play) | `4e7f703df5f5` | PASS (exit code 0) |
| [paramiko/paramiko](https://github.com/paramiko/paramiko) | `0e9ccb91e0f9` | PASS (exit code 0) |
| [AUTOMATIC1111/stable-diffusion-webui](https://github.com/AUTOMATIC1111/stable-diffusion-webui) | `82a973c04367` | PASS (exit code 0) |
| [dflook/terraform-github-actions](https://github.com/dflook/terraform-github-actions) | `049f2bade585` | PASS (exit code 0) |
| [nextlevelbuilder/ui-ux-pro-max-skill](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill) | `72e5fc76a4f3` | PASS (exit code 0) |
| [simpleai-team/simpleai](https://github.com/simpleai-team/simpleai) | `f231a4c08b4f` | PASS (exit code 0) |
| [Graphify-Labs/graphify](https://github.com/Graphify-Labs/graphify) | `0f22ae762e3e` | PASS (exit code 0) |
| [github/spec-kit](https://github.com/github/spec-kit) | `f2010547121b` | PASS (exit code 0) |
| [darknessomi/musicbox](https://github.com/darknessomi/musicbox) | `6c0debb3b931` | PASS (exit code 0) |
| [otto-torino/django-baton](https://github.com/otto-torino/django-baton) | `02062f42fe14` | PASS (exit code 0) |
| [langchain-ai/langchain](https://github.com/langchain-ai/langchain) | `30c4e38d71c2` | PASS (exit code 0) |
| [piglei/ai-vocabulary-builder](https://github.com/piglei/ai-vocabulary-builder) | `c7aa55b98801` | PASS (exit code 0) |
| [Comfy-Org/ComfyUI](https://github.com/Comfy-Org/ComfyUI) | `7c78b5641ab2` | PASS (exit code 0) |
| [pymc-devs/pymc](https://github.com/pymc-devs/pymc) | `92dbdb6cde6c` | PASS (exit code 0) |
| [ADLab-AutoDrive/BEVFusion](https://github.com/ADLab-AutoDrive/BEVFusion) | `fb4384ca05ca` | PASS (exit code 0) |
| [HKUDS/AutoAgent](https://github.com/HKUDS/AutoAgent) | `16c12b052ef2` | PASS (exit code 0) |
| [sehmaschine/django-filebrowser](https://github.com/sehmaschine/django-filebrowser) | `8efba882ff45` | PASS (exit code 0) |
| [ytdl-org/youtube-dl](https://github.com/ytdl-org/youtube-dl) | `bc069d2bb40b` | PASS (exit code 0) |
| [falconry/falcon](https://github.com/falconry/falcon) | `5fd985e8e468` | PASS (exit code 0) |
| [browser-use/browser-use](https://github.com/browser-use/browser-use) | `456ff150afb8` | PASS (exit code 0) |
| [tobymao/sqlglot](https://github.com/tobymao/sqlglot) | `ba0651085c69` | PASS (exit code 0) |
| [JesusFreke/lalboard](https://github.com/JesusFreke/lalboard) | `eddf521062c8` | PASS (exit code 0) |
| [concept-graphs/concept-graphs](https://github.com/concept-graphs/concept-graphs) | `93277a02bd89` | PASS (exit code 0) |
| [jiaaro/pydub](https://github.com/jiaaro/pydub) | `103e339d3bc7` | PASS (exit code 0) |
| [Panniantong/Agent-Reach](https://github.com/Panniantong/Agent-Reach) | `8d9ecc1f5521` | PASS (exit code 0) |
| [poljar/weechat-matrix](https://github.com/poljar/weechat-matrix) | `feae9fda26ea` | PASS (exit code 0) |
| [openai/whisper](https://github.com/openai/whisper) | `86098128c0b4` | PASS (exit code 0) |
| [harlanhong/CVPR2022-DaGAN](https://github.com/harlanhong/CVPR2022-DaGAN) | `052ad359a019` | PASS (exit code 0) |
| [D4Vinci/Scrapling](https://github.com/D4Vinci/Scrapling) | `938867232230` | PASS (exit code 0) |
| [Jakeschincariol/day-trader-skill](https://github.com/Jakeschincariol/day-trader-skill) | `3d0f4ef6986f` | PASS (exit code 0) |
| [fastapi/fastapi](https://github.com/fastapi/fastapi) | `05e6df7e906c` | PASS (exit code 0) |
| [meituan-longcat/LongCat-Video](https://github.com/meituan-longcat/LongCat-Video) | `58eb336edc5c` | PASS (exit code 0) |
| [gcovr/gcovr](https://github.com/gcovr/gcovr) | `b830bb081f51` | PASS (exit code 0) |
| [py2exe/py2exe](https://github.com/py2exe/py2exe) | `1be98bd71ac7` | PASS (exit code 0) |
| [dataabc/weiboSpider](https://github.com/dataabc/weiboSpider) | `720d52a58aef` | PASS (exit code 0) |
| [51bitquant/binance_grid_trader](https://github.com/51bitquant/binance_grid_trader) | `97a65982541b` | PASS (exit code 0) |
| [nvbn/thefuck](https://github.com/nvbn/thefuck) | `c7e7e1d884d3` | PASS (exit code 0) |
| [lovit/soynlp](https://github.com/lovit/soynlp) | `503eaee28799` | PASS (exit code 0) |
| [xonsh/xonsh](https://github.com/xonsh/xonsh) | `68f4a0c59f71` | PASS (exit code 0) |
| [3b1b/manim](https://github.com/3b1b/manim) | `fafa083a4fb2` | PASS (exit code 0) |
| [odysseus-dev/odysseus](https://github.com/odysseus-dev/odysseus) | `eb40e40ba424` | PASS (exit code 0) |
| [domlysz/BlenderGIS](https://github.com/domlysz/BlenderGIS) | `2add45ffec54` | PASS (exit code 0) |
| [VoltaML/voltaML-fast-stable-diffusion](https://github.com/VoltaML/voltaML-fast-stable-diffusion) | `1aea33bb7a37` | PASS (exit code 0) |
| [taehoonlee/tensornets](https://github.com/taehoonlee/tensornets) | `c9b1d78f8068` | PASS (exit code 0) |
| [aliyun/aliyun-oss-python-sdk](https://github.com/aliyun/aliyun-oss-python-sdk) | `eb329ec91d24` | PASS (exit code 0) |
| [unclecode/crawl4ai](https://github.com/unclecode/crawl4ai) | `4e4bab5d44a7` | PASS (exit code 0) |
| [666ghj/MiroFish](https://github.com/666ghj/MiroFish) | `7657031ac011` | PASS (exit code 0) |
| [kartograph/kartograph.py](https://github.com/kartograph/kartograph.py) | `815929e85e8b` | PASS (exit code 0) |
| [PeterL1n/RobustVideoMatting](https://github.com/PeterL1n/RobustVideoMatting) | `53d74c682673` | PASS (exit code 0) |
| [fportantier/habu](https://github.com/fportantier/habu) | `9868861bd728` | PASS (exit code 0) |
| [platformio/platformio-core](https://github.com/platformio/platformio-core) | `d8c21353ee2e` | PASS (exit code 0) |
| [superdesigndev/treg](https://github.com/superdesigndev/treg) | `2f7c0755c98b` | PASS (exit code 0) |
| [pwr-Solaar/Solaar](https://github.com/pwr-Solaar/Solaar) | `e7304c4c451c` | PASS (exit code 0) |
| [kennbroorg/iKy](https://github.com/kennbroorg/iKy) | `03ffb4ce99f0` | PASS (exit code 0) |
| [abi/screenshot-to-code](https://github.com/abi/screenshot-to-code) | `f2e5bbdd1dd5` | PASS (exit code 0) |
| [conan-io/conan](https://github.com/conan-io/conan) | `704b960a09ed` | PASS (exit code 0) |
| [runesleo/x-reader](https://github.com/runesleo/x-reader) | `92c7be64697b` | PASS (exit code 0) |
| [OpenBMB/VisRAG](https://github.com/OpenBMB/VisRAG) | `56f9785bf838` | PASS (exit code 0) |
| [autonomousvision/stylegan-xl](https://github.com/autonomousvision/stylegan-xl) | `4241ff9cfeb6` | PASS (exit code 0) |
| [usestrix/strix](https://github.com/usestrix/strix) | `9ed84f99c8f1` | PASS (exit code 0) |
| [RecursiveMAS/RecursiveMAS](https://github.com/RecursiveMAS/RecursiveMAS) | `cbfcaab56c9a` | PASS (exit code 0) |
| [saulpw/visidata](https://github.com/saulpw/visidata) | `68d8ac313f5f` | PASS (exit code 0) |
| [hiyouga/LlamaFactory](https://github.com/hiyouga/LlamaFactory) | `aef9c06ff4e2` | PASS (exit code 0) |
| [tensorflow/transform](https://github.com/tensorflow/transform) | `deefef17a969` | PASS (exit code 0) |
| [ScottSloan/Bili23-Downloader](https://github.com/ScottSloan/Bili23-Downloader) | `50594cd1f8ef` | PASS (exit code 0) |
| [oumi-ai/oumi](https://github.com/oumi-ai/oumi) | `c0bb5eb6ea3b` | PASS (exit code 0) |
| [cv-cat/XHS_ALL_IN_ONE](https://github.com/cv-cat/XHS_ALL_IN_ONE) | `e86f82bbf07e` | PASS (exit code 0) |
| [Alishahryar1/free-claude-code](https://github.com/Alishahryar1/free-claude-code) | `919a94f97607` | PASS (exit code 0) |
| [asgeirtj/system_prompts_leaks](https://github.com/asgeirtj/system_prompts_leaks) | `c607f91ed3e6` | PASS (exit code 0) |
| [angr/angr](https://github.com/angr/angr) | `48d4130c44d2` | PASS (exit code 0) |
| [binary-husky/gpt_academic](https://github.com/binary-husky/gpt_academic) | `d6bde0fa5437` | PASS (exit code 0) |
| [spyder-ide/spyder](https://github.com/spyder-ide/spyder) | `a1dd1ccbc85d` | PASS (exit code 0) |
| [ansible/ansible](https://github.com/ansible/ansible) | `cd313f0a8650` | PASS (exit code 0) |
| [tox-dev/filelock](https://github.com/tox-dev/filelock) | `be45d684b9ea` | PASS (exit code 0) |
| [FoundationAgents/MetaGPT](https://github.com/FoundationAgents/MetaGPT) | `11cdf466d042` | PASS (exit code 0) |
| [mem0ai/mem0](https://github.com/mem0ai/mem0) | `a330119bda24` | PASS (exit code 0) |
| [HypothesisWorks/hypothesis](https://github.com/HypothesisWorks/hypothesis) | `16dc3c921318` | PASS (exit code 0) |
| [Kuaishou-OneRec/OpenOneRec](https://github.com/Kuaishou-OneRec/OpenOneRec) | `a969edcadd57` | PASS (exit code 0) |
| [scikit-hep/awkward](https://github.com/scikit-hep/awkward) | `2b1e4ec35d33` | PASS (exit code 0) |
| [MemPalace/mempalace](https://github.com/MemPalace/mempalace) | `87ae5024d8ee` | PASS (exit code 0) |
| [kivy/python-for-android](https://github.com/kivy/python-for-android) | `9562d1b4f306` | PASS (exit code 0) |
| [exo-explore/exo](https://github.com/exo-explore/exo) | `a60b95698ca8` | PASS (exit code 0) |
| [ashawkey/stable-dreamfusion](https://github.com/ashawkey/stable-dreamfusion) | `5550b91862a3` | PASS (exit code 0) |
| [fal-ai/fal](https://github.com/fal-ai/fal) | `a2eea8d23a71` | PASS (exit code 0) |
| [wshobson/agents](https://github.com/wshobson/agents) | `c96b5f6552db` | PASS (exit code 0) |
| [apple-aiml-research/ml-ferret](https://github.com/apple-aiml-research/ml-ferret) | `25985c2c4f24` | PASS (exit code 0) |
| [LAION-AI/Open-Assistant](https://github.com/LAION-AI/Open-Assistant) | `f1e6ed9526f5` | PASS (exit code 0) |
| [miniflux/v2](https://github.com/miniflux/v2) | `f3b0e65c904b` | PASS (exit code 0) |
| [NyaaPantsu/nyaa](https://github.com/NyaaPantsu/nyaa) | `ee808dc7a18e` | PASS (exit code 0) |
| [ollama/ollama](https://github.com/ollama/ollama) | `8ae8acb81afb` | PASS (exit code 0) |
| [anchore/syft](https://github.com/anchore/syft) | `bbb56b7d5a55` | PASS (exit code 0) |
| [michaelsauter/crane](https://github.com/michaelsauter/crane) | `3b3319fea8f0` | PASS (exit code 0) |
| [lib/pq](https://github.com/lib/pq) | `5e0c05ba8427` | PASS (exit code 0) |
| [piotrnar/gocoin](https://github.com/piotrnar/gocoin) | `ca8789c57a30` | PASS (exit code 0) |
| [ThreeDotsLabs/watermill](https://github.com/ThreeDotsLabs/watermill) | `462225d7ef4f` | PASS (exit code 0) |
| [JuliusBrussee/caveman](https://github.com/JuliusBrussee/caveman) | `e74a11ccdb38` | PASS (exit code 0) |
| [gruntwork-io/terragrunt](https://github.com/gruntwork-io/terragrunt) | `9f78f47697cf` | PASS (exit code 0) |
| [faceair/clash-speedtest](https://github.com/faceair/clash-speedtest) | `1e1fb9e2bbb2` | PASS (exit code 0) |
| [google/go-cloud](https://github.com/google/go-cloud) | `24606b8ed40f` | PASS (exit code 0) |
| [safebucket/safebucket](https://github.com/safebucket/safebucket) | `02eff0b04f5a` | PASS (exit code 0) |
| [fatedier/frp](https://github.com/fatedier/frp) | `a2c975efb5e5` | PASS (exit code 0) |
| [gorse-io/gorse](https://github.com/gorse-io/gorse) | `ef05eb6f851e` | PASS (exit code 0) |
| [samber/oops](https://github.com/samber/oops) | `71de68243685` | PASS (exit code 0) |
| [syncthing/syncthing](https://github.com/syncthing/syncthing) | `1107b3cd11db` | PASS (exit code 0) |
| [etcd-io/bbolt](https://github.com/etcd-io/bbolt) | `710ad6990eba` | PASS (exit code 0) |
| [aarzilli/nucular](https://github.com/aarzilli/nucular) | `37de78906f86` | PASS (exit code 0) |
| [gohugoio/hugo](https://github.com/gohugoio/hugo) | `b3d0a6df018f` | PASS (exit code 0) |
| [SpecterOps/AzureHound](https://github.com/SpecterOps/AzureHound) | `ce5b989ffe6c` | PASS (exit code 0) |
| [gin-gonic/gin](https://github.com/gin-gonic/gin) | `0f09c3a9b462` | PASS (exit code 0) |
| [gomodule/redigo](https://github.com/gomodule/redigo) | `57c8b99ccb90` | PASS (exit code 0) |
| [junegunn/fzf](https://github.com/junegunn/fzf) | `ed173e71e44b` | PASS (exit code 0) |
| [tmc/langchaingo](https://github.com/tmc/langchaingo) | `3308821182c0` | PASS (exit code 0) |
| [reviewdog/reviewdog](https://github.com/reviewdog/reviewdog) | `056fdfbf68ce` | PASS (exit code 0) |
| [element-hq/dendrite](https://github.com/element-hq/dendrite) | `08cac1ccf0a4` | PASS (exit code 0) |
| [netdata/netdata](https://github.com/netdata/netdata) | `7d96f6573502` | PASS (exit code 0) |
| [tidwall/tile38](https://github.com/tidwall/tile38) | `3b354aee0785` | PASS (exit code 0) |
| [caddyserver/caddy](https://github.com/caddyserver/caddy) | `679806f92d49` | PASS (exit code 0) |
| [cloudnative-pg/cloudnative-pg](https://github.com/cloudnative-pg/cloudnative-pg) | `62303c5680b8` | PASS (exit code 0) |
| [failsafe-security/artex](https://github.com/failsafe-security/artex) | `b054a35f6a01` | PASS (exit code 0) |
| [nektos/act](https://github.com/nektos/act) | `ac4c09993f47` | PASS (exit code 0) |
| [real-web-world/hh-lol-prophet](https://github.com/real-web-world/hh-lol-prophet) | `e81d7b8eb974` | PASS (exit code 0) |
| [prometheus/prometheus](https://github.com/prometheus/prometheus) | `1e794b83ad0d` | PASS (exit code 0) |
| [gokcehan/lf](https://github.com/gokcehan/lf) | `8b8780299a83` | PASS (exit code 0) |
| [gotomicro/ego](https://github.com/gotomicro/ego) | `5eb2a4041b0d` | PASS (exit code 0) |
| [traefik/traefik](https://github.com/traefik/traefik) | `8fcaa7cda47c` | PASS (exit code 0) |
| [goksan/statusnook](https://github.com/goksan/statusnook) | `a24ddc0bfafe` | PASS (exit code 0) |
| [usememos/memos](https://github.com/usememos/memos) | `bf6cdfcf0638` | PASS (exit code 0) |
| [flannel-io/flannel](https://github.com/flannel-io/flannel) | `87f7078166ef` | PASS (exit code 0) |
| [v2fly/geoip](https://github.com/v2fly/geoip) | `dcb3001639b4` | PASS (exit code 0) |
| [rclone/rclone](https://github.com/rclone/rclone) | `cd9c861693c8` | PASS (exit code 0) |
| [sosedoff/pgweb](https://github.com/sosedoff/pgweb) | `e4858a16d8e0` | PASS (exit code 0) |
| [qifengzhang007/GinSkeleton](https://github.com/qifengzhang007/GinSkeleton) | `a0c2d094657e` | PASS (exit code 0) |
| [router-for-me/CLIProxyAPI](https://github.com/router-for-me/CLIProxyAPI) | `47f18e4d82bd` | PASS (exit code 0) |
| [go-gitea/gitea](https://github.com/go-gitea/gitea) | `3df804d7b8f1` | PASS (exit code 0) |
| [hybridgroup/gobot](https://github.com/hybridgroup/gobot) | `798be8ce070d` | PASS (exit code 0) |
| [multica-ai/multica](https://github.com/multica-ai/multica) | `392ca3d8463b` | PASS (exit code 0) |
| [alibaba/open-code-review](https://github.com/alibaba/open-code-review) | `d4f568f71d3a` | PASS (exit code 0) |
| [goplus/xgo](https://github.com/goplus/xgo) | `c70869bd8cc9` | PASS (exit code 0) |
| [netxfly/sec-dev-in-action-src](https://github.com/netxfly/sec-dev-in-action-src) | `332d60421f58` | PASS (exit code 0) |
| [wagoodman/dive](https://github.com/wagoodman/dive) | `75dea9077a4f` | PASS (exit code 0) |
| [certimate-go/certimate](https://github.com/certimate-go/certimate) | `4734ac1d1d97` | PASS (exit code 0) |
| [etcd-io/etcd](https://github.com/etcd-io/etcd) | `4e090c033abc` | PASS (exit code 0) |
| [QuantumNous/new-api](https://github.com/QuantumNous/new-api) | `81c1fd20efad` | PASS (exit code 0) |
| [ethereum/go-ethereum](https://github.com/ethereum/go-ethereum) | `bbafd66b66f5` | PASS (exit code 0) |
| [kubernetes-sigs/kubebuilder](https://github.com/kubernetes-sigs/kubebuilder) | `eadb62de0521` | PASS (exit code 0) |
| [prometheus/statsd_exporter](https://github.com/prometheus/statsd_exporter) | `9410ef850538` | PASS (exit code 0) |
| [MHSanaei/3x-ui](https://github.com/MHSanaei/3x-ui) | `22ffae302fcb` | PASS (exit code 0) |
| [runatlantis/atlantis](https://github.com/runatlantis/atlantis) | `d04d61cd377d` | PASS (exit code 0) |
| [mudler/LocalRecall](https://github.com/mudler/LocalRecall) | `09926f78c8cf` | PASS (exit code 0) |
| [bitnami/sealed-secrets](https://github.com/bitnami/sealed-secrets) | `53625dfe02d8` | PASS (exit code 0) |
| [AlistGo/alist](https://github.com/AlistGo/alist) | `92e745360766` | PASS (exit code 0) |
| [google/pprof](https://github.com/google/pprof) | `084b33a85f63` | PASS (exit code 0) |
| [sijms/go-ora](https://github.com/sijms/go-ora) | `62f8a42fe821` | PASS (exit code 0) |
| [hashicorp/terraform](https://github.com/hashicorp/terraform) | `b07e3171bff4` | PASS (exit code 0) |
| [gtsteffaniak/filebrowser](https://github.com/gtsteffaniak/filebrowser) | `1672af6a6ffc` | PASS (exit code 0) |
| [bqlpfy/flux-panel](https://github.com/bqlpfy/flux-panel) | `9b5ccdb1f428` | PASS (exit code 0) |
| [gogs/gogs](https://github.com/gogs/gogs) | `43bf2190ee54` | PASS (exit code 0) |
| [quexten/goldwarden](https://github.com/quexten/goldwarden) | `7727d3ac291d` | PASS (exit code 0) |
| [v2ray/v2ray-core](https://github.com/v2ray/v2ray-core) | `d80440f3d57b` | PASS (exit code 0) |
| [mark3labs/mcp-go](https://github.com/mark3labs/mcp-go) | `bab30b2377e2` | PASS (exit code 0) |
| [twpayne/go-geom](https://github.com/twpayne/go-geom) | `c07c342b4159` | PASS (exit code 0) |
| [mvdan/sh](https://github.com/mvdan/sh) | `9780540a62e1` | PASS (exit code 0) |
| [charmbracelet/bubbletea](https://github.com/charmbracelet/bubbletea) | `f510168f1895` | PASS (exit code 0) |
| [spf13/cobra](https://github.com/spf13/cobra) | `adbc8813901b` | PASS (exit code 0) |
| [hashicorp/raft](https://github.com/hashicorp/raft) | `dd4346dbb127` | PASS (exit code 0) |
| [rcrowley/go-tigertonic](https://github.com/rcrowley/go-tigertonic) | `a26c5e8568b0` | PASS (exit code 0) |
| [danielmiessler/Fabric](https://github.com/danielmiessler/Fabric) | `d3ee2c3bfbc6` | PASS (exit code 0) |
| [kubernetes-sigs/external-dns](https://github.com/kubernetes-sigs/external-dns) | `aa9e2d9a85a2` | PASS (exit code 0) |
| [redcode-labs/Coldfire](https://github.com/redcode-labs/Coldfire) | `72e0ebf8537d` | PASS (exit code 0) |
| [yliu7949/KouShare-dl](https://github.com/yliu7949/KouShare-dl) | `05d9ce133df5` | PASS (exit code 0) |
| [smallstep/certificates](https://github.com/smallstep/certificates) | `41fe0e9aecd2` | PASS (exit code 0) |
| [schollz/croc](https://github.com/schollz/croc) | `91f07e7cecf0` | PASS (exit code 0) |
| [dinedal/textql](https://github.com/dinedal/textql) | `e6545d501ca9` | PASS (exit code 0) |
| [onsi/ginkgo](https://github.com/onsi/ginkgo) | `7035669bb556` | PASS (exit code 0) |
| [itzg/mc-router](https://github.com/itzg/mc-router) | `d1930b47a03d` | PASS (exit code 0) |
| [charmbracelet/bubbles](https://github.com/charmbracelet/bubbles) | `0c1a4915f403` | PASS (exit code 0) |
| [vishen/go-chromecast](https://github.com/vishen/go-chromecast) | `17b10a3630ac` | PASS (exit code 0) |
| [teamhanko/hanko](https://github.com/teamhanko/hanko) | `686a57519873` | PASS (exit code 0) |
| [zombiezen/go-sqlite](https://github.com/zombiezen/go-sqlite) | `ca2041ed3dd2` | PASS (exit code 0) |
| [gofiber/fiber](https://github.com/gofiber/fiber) | `0d4d872a29e8` | PASS (exit code 0) |
| [evilmartians/lefthook](https://github.com/evilmartians/lefthook) | `179bc8c85f53` | PASS (exit code 0) |
| [go-gorm/gorm](https://github.com/go-gorm/gorm) | `ead4e04ba7c6` | PASS (exit code 0) |
| [google/badwolf](https://github.com/google/badwolf) | `6cde56dbc7db` | PASS (exit code 0) |
| [securego/gosec](https://github.com/securego/gosec) | `244f1f6f4d1d` | PASS (exit code 0) |
| [HoudiniGraphql/houdini](https://github.com/HoudiniGraphql/houdini) | `ed025d020fa4` | PASS (exit code 0) |
| [GoAdminGroup/go-admin](https://github.com/GoAdminGroup/go-admin) | `c47763c7bb63` | PASS (exit code 0) |
| [docker/compose](https://github.com/docker/compose) | `e68a65737b2f` | PASS (exit code 0) |
| [pgmq/pgmq](https://github.com/pgmq/pgmq) | `51468f6ba2af` | not checked (exit code 0) |
| [oracle-samples/db-sample-schemas](https://github.com/oracle-samples/db-sample-schemas) | `6660bad68c07` | not checked (exit code 0) |
| [BrentOzarULTD/SQL-Server-First-Responder-Kit](https://github.com/BrentOzarULTD/SQL-Server-First-Responder-Kit) | `5d3a6811a44e` | not checked (exit code 0) |
| [olahallengren/sql-server-maintenance-solution](https://github.com/olahallengren/sql-server-maintenance-solution) | `41617578643e` | not checked (exit code 0) |
| [smpetersgithub/AdvancedSQLPuzzles](https://github.com/smpetersgithub/AdvancedSQLPuzzles) | `4fe0cac6e23f` | not checked (exit code 0) |
| [chinnonsantos/sql-paises-estados-cidades](https://github.com/chinnonsantos/sql-paises-estados-cidades) | `a705674ebf1e` | not checked (exit code 0) |
| [openmaptiles/openmaptiles](https://github.com/openmaptiles/openmaptiles) | `6c11838d3803` | not checked (exit code 0) |
| [pgpartman/pg_partman](https://github.com/pgpartman/pg_partman) | `e0a6c384a6c7` | not checked (exit code 0) |
| [lerocha/chinook-database](https://github.com/lerocha/chinook-database) | `7f67772503d7` | not checked (exit code 0) |
| [rin-nas/postgresql-patterns-library](https://github.com/rin-nas/postgresql-patterns-library) | `657ba2af7b08` | not checked (exit code 0) |
| [postgis/postgis](https://github.com/postgis/postgis) | `75af069142a6` | not checked (exit code 0) |
| [darold/pgFormatter](https://github.com/darold/pgFormatter) | `3aab449352e0` | not checked (exit code 0) |
| [NikolayS/PgQue](https://github.com/NikolayS/PgQue) | `c75cd8da5005` | not checked (exit code 0) |
| [tanelpoder/tpt-oracle](https://github.com/tanelpoder/tpt-oracle) | `45f0a4e15502` | not checked (exit code 0) |
| [erikdarlingdata/DarlingData](https://github.com/erikdarlingdata/DarlingData) | `bf5a0666c2b5` | not checked (exit code 0) |
| [NixOS/hydra](https://github.com/NixOS/hydra) | `e181b587af32` | not checked (exit code 0) |
| [amachanic/sp_whoisactive](https://github.com/amachanic/sp_whoisactive) | `40ac17b8e61a` | not checked (exit code 0) |
| [microsoft/fhir-server](https://github.com/microsoft/fhir-server) | `12673f5b31ab` | not checked (exit code 0) |
| [cahyadsn/wilayah](https://github.com/cahyadsn/wilayah) | `c2eff0881e3c` | not checked (exit code 0) |
| [utPLSQL/utPLSQL](https://github.com/utPLSQL/utPLSQL) | `01a89eae1b35` | not checked (exit code 0) |
| [NikolayS/postgres_dba](https://github.com/NikolayS/postgres_dba) | `d5c63fd11784` | not checked (exit code 0) |
| [trickerer/Trinity-Bots](https://github.com/trickerer/Trinity-Bots) | `a2a13b24d47b` | not checked (exit code 0) |
| [theory/pgtap](https://github.com/theory/pgtap) | `21ceed193bf3` | not checked (exit code 0) |
| [starkfell/100DaysOfIaC](https://github.com/starkfell/100DaysOfIaC) | `3b986fca6d53` | not checked (exit code 0) |
| [aquametalabs/aquameta](https://github.com/aquametalabs/aquameta) | `ec5dbe6b84ea` | not checked (exit code 0) |
| [jOOQ/sakila](https://github.com/jOOQ/sakila) | `e089a5b1ec9a` | not checked (exit code 0) |
| [microsoft/Windows-appsample-customers-orders-database](https://github.com/microsoft/Windows-appsample-customers-orders-database) | `247226c93728` | not checked (exit code 0) |
| [dbkangaroo/kangaroo](https://github.com/dbkangaroo/kangaroo) | `79018b4200ff` | not checked (exit code 0) |
| [mqttsnet/thinglinks](https://github.com/mqttsnet/thinglinks) | `3705ee1564fa` | not checked (exit code 0) |
| [marcingminski/sqlwatch](https://github.com/marcingminski/sqlwatch) | `7273c6cba78c` | not checked (exit code 0) |
| [lorint/AdventureWorks-for-Postgres](https://github.com/lorint/AdventureWorks-for-Postgres) | `b474991f0df1` | not checked (exit code 0) |
| [3dcitydb/3dcitydb](https://github.com/3dcitydb/3dcitydb) | `c2c3ab6609a9` | not checked (exit code 0) |
| [geocompass/pg-coordtransform](https://github.com/geocompass/pg-coordtransform) | `e5cf4ab0aea0` | not checked (exit code 0) |
| [tSQLt-org/tSQLt](https://github.com/tSQLt-org/tSQLt) | `4a921d0dacfb` | not checked (exit code 0) |
| [pljson/pljson](https://github.com/pljson/pljson) | `09a54e4e9318` | not checked (exit code 0) |
| [andrelugomes/digital-innovation-one](https://github.com/andrelugomes/digital-innovation-one) | `31982544848f` | not checked (exit code 0) |
| [Abstrct/Schemaverse](https://github.com/Abstrct/Schemaverse) | `47c01f886b21` | not checked (exit code 0) |
| [basedosdados/sdk](https://github.com/basedosdados/sdk) | `df859a6e71e2` | not checked (exit code 0) |
| [pgpointcloud/pointcloud](https://github.com/pgpointcloud/pointcloud) | `1770ff343183` | not checked (exit code 0) |
| [pgq/pgq](https://github.com/pgq/pgq) | `be3d2cee3fc7` | not checked (exit code 0) |
| [pgMemento/pgMemento](https://github.com/pgMemento/pgMemento) | `f09c44c96c55` | not checked (exit code 0) |
| [siqichen-usc/LeetCode-SQL-Summary](https://github.com/siqichen-usc/LeetCode-SQL-Summary) | `90114213c3ba` | not checked (exit code 0) |
| [bnagy/cgasm](https://github.com/bnagy/cgasm) | `6c54b38020a0` | not checked (exit code 0) |
| [postgis/h3-pg](https://github.com/postgis/h3-pg) | `f960a574eab6` | not checked (exit code 0) |
| [czwbig/Tmall_JavaEE](https://github.com/czwbig/Tmall_JavaEE) | `0a96527e8402` | not checked (exit code 0) |
| [Hameds/IranCountryDivisions](https://github.com/Hameds/IranCountryDivisions) | `37c01f5e776b` | not checked (exit code 0) |
| [powa-team/pg_qualstats](https://github.com/powa-team/pg_qualstats) | `ef98c7ec0613` | not checked (exit code 0) |
| [MontageD/nuxt-maopingshou](https://github.com/MontageD/nuxt-maopingshou) | `fe32517dc24c` | not checked (exit code 0) |
| [babelfish-for-postgresql/babelfish_extensions](https://github.com/babelfish-for-postgresql/babelfish_extensions) | `2a354b28e440` | not checked (exit code 0) |
| [xocolatl/periods](https://github.com/xocolatl/periods) | `b7bc4eac98d5` | not checked (exit code 0) |
| [DavidSchanzer/Sql-Server-DBA-Toolbox](https://github.com/DavidSchanzer/Sql-Server-DBA-Toolbox) | `64ff78e00dd8` | not checked (exit code 0) |
| [oraclebase/dba](https://github.com/oraclebase/dba) | `a3115408f679` | not checked (exit code 0) |
| [Dogkann/sql-calisma-ornekleri](https://github.com/Dogkann/sql-calisma-ornekleri) | `868734654821` | not checked (exit code 0) |
| [pgflow-dev/pgflow](https://github.com/pgflow-dev/pgflow) | `10b15f1641d1` | not checked (exit code 0) |
| [microsoft/Azure_Synapse_Toolbox](https://github.com/microsoft/Azure_Synapse_Toolbox) | `af39147d2449` | not checked (exit code 0) |
| [supabase/splinter](https://github.com/supabase/splinter) | `cc529aa9d3ee` | not checked (exit code 0) |
| [OHDSI/Vocabulary-v5.0](https://github.com/OHDSI/Vocabulary-v5.0) | `fd0ca46c1b41` | not checked (exit code 0) |
| [hasura/graphql-bench](https://github.com/hasura/graphql-bench) | `679efdc49e98` | not checked (exit code 0) |
| [pgspider/sqlite_fdw](https://github.com/pgspider/sqlite_fdw) | `ea52a24f63dd` | not checked (exit code 0) |
| [drobcosta/digital_innovation_one](https://github.com/drobcosta/digital_innovation_one) | `4692c08e41b6` | not checked (exit code 0) |
| [vibhorkum/pg_background](https://github.com/vibhorkum/pg_background) | `989b0b453a7c` | not checked (exit code 0) |
| [crtsh/certwatch_db](https://github.com/crtsh/certwatch_db) | `f4a6bc75510d` | not checked (exit code 0) |
| [NikolayS/pg_ash](https://github.com/NikolayS/pg_ash) | `fa121471316f` | not checked (exit code 0) |
| [ether-camp/ethereum-harmony](https://github.com/ether-camp/ethereum-harmony) | `3b9e8186f79d` | not checked (exit code 0) |
| [supabase-community/supabase-graphql-example](https://github.com/supabase-community/supabase-graphql-example) | `504560d3124a` | not checked (exit code 0) |
| [wuchong/flink-sql-demo](https://github.com/wuchong/flink-sql-demo) | `208f8902a10a` | not checked (exit code 0) |
| [TexanInParis/Effective-SQL](https://github.com/TexanInParis/Effective-SQL) | `8047973838c2` | not checked (exit code 0) |
| [pgspider/parquet_s3_fdw](https://github.com/pgspider/parquet_s3_fdw) | `cf4384dba7d1` | not checked (exit code 0) |
| [sivers/sivers](https://github.com/sivers/sivers) | `f7c6d2e0ec7a` | not checked (exit code 0) |
| [jeesun/oauthserver](https://github.com/jeesun/oauthserver) | `c4643ec3569f` | not checked (exit code 0) |
| [rrg92/sqlserver-lib](https://github.com/rrg92/sqlserver-lib) | `926096d87987` | not checked (exit code 0) |
| [cseagle/fREedom](https://github.com/cseagle/fREedom) | `49dda0d45799` | not checked (exit code 0) |
| [stac-utils/pgstac](https://github.com/stac-utils/pgstac) | `a2a214b64c82` | not checked (exit code 0) |
| [yudaocode/yudao-boot-mini](https://github.com/yudaocode/yudao-boot-mini) | `f03151e85edf` | not checked (exit code 0) |
| [orbisgis/h2gis](https://github.com/orbisgis/h2gis) | `c11ef1db28d7` | not checked (exit code 0) |
| [journeyapps/node-sqlcipher](https://github.com/journeyapps/node-sqlcipher) | `5240d730c9c9` | not checked (exit code 0) |
| [czwbig/Tmall_SSM](https://github.com/czwbig/Tmall_SSM) | `21e5b60451c4` | not checked (exit code 0) |
| [deajan/osync](https://github.com/deajan/osync) | `c3f77008b1ac` | not checked (exit code 0) |
| [ohmyzsh/ohmyzsh](https://github.com/ohmyzsh/ohmyzsh) | `abfce729ab56` | not checked (exit code 0) |
| [msitarzewski/agency-agents](https://github.com/msitarzewski/agency-agents) | `8ae6164602c9` | not checked (exit code 0) |
| [telekom-security/tpotce](https://github.com/telekom-security/tpotce) | `9c3ae4aea976` | not checked (exit code 0) |
| [nvm-sh/nvm](https://github.com/nvm-sh/nvm) | `3bf66860904e` | not checked (exit code 0) |
| [tw93/Mole](https://github.com/tw93/Mole) | `eaa95f99148e` | not checked (exit code 0) |
| [frankbria/ralph-claude-code](https://github.com/frankbria/ralph-claude-code) | `a487bc6136a3` | not checked (exit code 0) |
| [pi-hole/pi-hole](https://github.com/pi-hole/pi-hole) | `f7c0220e63e7` | not checked (exit code 0) |
| [getsentry/self-hosted](https://github.com/getsentry/self-hosted) | `835245951d60` | not checked (exit code 0) |
| [romkatv/powerlevel10k](https://github.com/romkatv/powerlevel10k) | `50a35cc8d9f1` | not checked (exit code 0) |
| [dockur/windows](https://github.com/dockur/windows) | `013ea27498e0` | not checked (exit code 0) |
| [Danilop95/Proxmox-Enhanced-Configuration-Utility](https://github.com/Danilop95/Proxmox-Enhanced-Configuration-Utility) | `d00fd0d1abae` | not checked (exit code 0) |
| [ublue-os/bazzite](https://github.com/ublue-os/bazzite) | `b42cdec64f91` | not checked (exit code 0) |
| [acmesh-official/acme.sh](https://github.com/acmesh-official/acme.sh) | `5567d7fe7298` | not checked (exit code 0) |
| [omacom/omarchy](https://github.com/omacom/omarchy) | `a11b6a601579` | not checked (exit code 0) |
| [testssl/testssl.sh](https://github.com/testssl/testssl.sh) | `f14f6610b86f` | not checked (exit code 0) |
| [kunchenguid/firstmate](https://github.com/kunchenguid/firstmate) | `b119e42294ce` | not checked (exit code 0) |
| [RROrg/rr](https://github.com/RROrg/rr) | `ccf322ff697f` | not checked (exit code 0) |
| [community-scripts/ProxmoxVE](https://github.com/community-scripts/ProxmoxVE) | `2a0ec4415f89` | not checked (exit code 0) |
| [conversun/fnos-apps](https://github.com/conversun/fnos-apps) | `071eaaee2f30` | not checked (exit code 0) |
| [233boy/v2ray](https://github.com/233boy/v2ray) | `707ecf7601ff` | not checked (exit code 0) |
| [hwdsl2/setup-ipsec-vpn](https://github.com/hwdsl2/setup-ipsec-vpn) | `3a5a4548b027` | not checked (exit code 0) |
| [xiaoyaDev/xiaoya-alist](https://github.com/xiaoyaDev/xiaoya-alist) | `dae54c1b2bcd` | not checked (exit code 0) |
| [OthmanAdi/planning-with-files](https://github.com/OthmanAdi/planning-with-files) | `189fd09fecb2` | not checked (exit code 0) |
| [mbadolato/iTerm2-Color-Schemes](https://github.com/mbadolato/iTerm2-Color-Schemes) | `39d0d4d40d14` | not checked (exit code 0) |
| [prasanthrangan/hyprdots](https://github.com/prasanthrangan/hyprdots) | `3c8b0dfb5e7f` | not checked (exit code 0) |
| [yuaotian/go-cursor-help](https://github.com/yuaotian/go-cursor-help) | `2d00ebc01eb9` | not checked (exit code 0) |
| [HariSekhon/DevOps-Bash-tools](https://github.com/HariSekhon/DevOps-Bash-tools) | `0ab20dad6852` | not checked (exit code 0) |
| [six2dez/reconftw](https://github.com/six2dez/reconftw) | `39252113a854` | not checked (exit code 0) |
| [zsh-users/zsh-syntax-highlighting](https://github.com/zsh-users/zsh-syntax-highlighting) | `e6683f20e5c3` | not checked (exit code 0) |
| [mack-a/v2ray-agent](https://github.com/mack-a/v2ray-agent) | `b5d76b921f82` | not checked (exit code 0) |
| [teddysun/shadowsocks_install](https://github.com/teddysun/shadowsocks_install) | `333637c337f3` | not checked (exit code 0) |
| [huifer/WellAlly-health](https://github.com/huifer/WellAlly-health) | `f604350c8448` | not checked (exit code 0) |
| [v1s1t0r1sh3r3/airgeddon](https://github.com/v1s1t0r1sh3r3/airgeddon) | `40c6beb3082a` | not checked (exit code 0) |
| [spaceship-prompt/spaceship-prompt](https://github.com/spaceship-prompt/spaceship-prompt) | `ef7f71da6307` | not checked (exit code 0) |
| [grahampugh/erase-install](https://github.com/grahampugh/erase-install) | `f5e2da3ba457` | not checked (exit code 0) |
| [pivpn/pivpn](https://github.com/pivpn/pivpn) | `aa96de7d27bf` | not checked (exit code 0) |
| [docker-mailserver/docker-mailserver](https://github.com/docker-mailserver/docker-mailserver) | `4f61137c1db0` | not checked (exit code 0) |
| [hex/claude-council](https://github.com/hex/claude-council) | `f2f7f42122b2` | not checked (exit code 0) |
| [linux-surface/linux-surface](https://github.com/linux-surface/linux-surface) | `3c4b467134a9` | not checked (exit code 0) |
| [kossakovsky/selfhost-ai](https://github.com/kossakovsky/selfhost-ai) | `c586bc70c841` | not checked (exit code 0) |
| [SuperManito/LinuxMirrors](https://github.com/SuperManito/LinuxMirrors) | `7f8989fd2373` | not checked (exit code 0) |
| [eylenburg/linoffice](https://github.com/eylenburg/linoffice) | `407cf61ef572` | not checked (exit code 0) |
| [termux/termux-packages](https://github.com/termux/termux-packages) | `0e3fd66f6eed` | not checked (exit code 0) |
| [attogram/bash-screensavers](https://github.com/attogram/bash-screensavers) | `b6bb74a24352` | not checked (exit code 0) |
| [ohmybash/oh-my-bash](https://github.com/ohmybash/oh-my-bash) | `94c2977eda06` | not checked (exit code 0) |
| [z-shell/zi](https://github.com/z-shell/zi) | `5d095f60bb45` | not checked (exit code 0) |
| [woniuzfb/aios](https://github.com/woniuzfb/aios) | `70b95081e851` | not checked (exit code 0) |
| [zplug/zplug](https://github.com/zplug/zplug) | `cc6906ea7ea1` | not checked (exit code 0) |
| [mishakorzik/AllHackingTools](https://github.com/mishakorzik/AllHackingTools) | `def693c66c49` | not checked (exit code 0) |
| [1N3/Sn1per](https://github.com/1N3/Sn1per) | `0e1cbf415566` | not checked (exit code 0) |
| [sorin-ionescu/prezto](https://github.com/sorin-ionescu/prezto) | `a7c61670c349` | not checked (exit code 0) |
| [kaldi-asr/kaldi](https://github.com/kaldi-asr/kaldi) | `e02e35f0254b` | not checked (exit code 0) |
| [Bash-it/bash-it](https://github.com/Bash-it/bash-it) | `0191fca5df3e` | not checked (exit code 0) |
| [shibco/ableton-linux](https://github.com/shibco/ableton-linux) | `1b1f596d17bb` | not checked (exit code 0) |
| [bin456789/reinstall](https://github.com/bin456789/reinstall) | `d9ede3db41dd` | not checked (exit code 0) |
| [juewuy/ShellCrash](https://github.com/juewuy/ShellCrash) | `34b768b5a5df` | not checked (exit code 0) |
| [google/oss-fuzz](https://github.com/google/oss-fuzz) | `3a14bf2b9776` | not checked (exit code 0) |
| [MariaDB/mariadb-docker](https://github.com/MariaDB/mariadb-docker) | `0d99c3d3d774` | not checked (exit code 0) |
| [Dicklesworthstone/claude_code_agent_farm](https://github.com/Dicklesworthstone/claude_code_agent_farm) | `d88ba78ea5e5` | not checked (exit code 0) |
| [wnlen/clash-for-linux](https://github.com/wnlen/clash-for-linux) | `42c26d8ad443` | not checked (exit code 0) |
| [RetroPie/RetroPie-Setup](https://github.com/RetroPie/RetroPie-Setup) | `427e76216633` | not checked (exit code 0) |
| [Gogh-Co/Gogh](https://github.com/Gogh-Co/Gogh) | `fd715c810bb0` | not checked (exit code 0) |
| [armbian/build](https://github.com/armbian/build) | `591920430bab` | not checked (exit code 0) |
| [ChrisTitusTech/linutil](https://github.com/ChrisTitusTech/linutil) | `c20db8be2c11` | not checked (exit code 0) |
| [Eric86777/vps-tcp-tune](https://github.com/Eric86777/vps-tcp-tune) | `6b5c9ae67420` | not checked (exit code 0) |
| [Aegrah/PANIX](https://github.com/Aegrah/PANIX) | `98e2e502e08b` | not checked (exit code 0) |
| [PeonPing/peon-ping](https://github.com/PeonPing/peon-ping) | `c9e8dadaede5` | not checked (exit code 0) |
| [akinomyoga/ble.sh](https://github.com/akinomyoga/ble.sh) | `152942758f56` | not checked (exit code 0) |
| [GameServerManagers/LinuxGSM](https://github.com/GameServerManagers/LinuxGSM) | `98be8a980846` | not checked (exit code 0) |
| [ToyoDAdoubi/doubi](https://github.com/ToyoDAdoubi/doubi) | `28184d72b855` | not checked (exit code 0) |
| [hestiacp/hestiacp](https://github.com/hestiacp/hestiacp) | `f1ae6b717d5f` | not checked (exit code 0) |
| [AryanVBW/LinuxDroid](https://github.com/AryanVBW/LinuxDroid) | `f7a10cfd69fc` | not checked (exit code 0) |
| [nyldn/claude-octopus](https://github.com/nyldn/claude-octopus) | `dfb3c173baa2` | not checked (exit code 0) |
| [sno-ai/sno-station-skills](https://github.com/sno-ai/sno-station-skills) | `531dad8d2619` | not checked (exit code 0) |
| [bitnami/containers](https://github.com/bitnami/containers) | `6a1ecf9482f8` | not checked (exit code 0) |
| [fluffypony/dothething](https://github.com/fluffypony/dothething) | `adfbcb51fa39` | not checked (exit code 0) |
| [jedi4ever/veewee](https://github.com/jedi4ever/veewee) | `0173803b6d9c` | not checked (exit code 0) |
| [leebaird/discover](https://github.com/leebaird/discover) | `82c20ee5072f` | not checked (exit code 0) |
| [BrowserBox/BrowserBox](https://github.com/BrowserBox/BrowserBox) | `bfe19bc86dcb` | not checked (exit code 0) |
| [e-m-b-a/emba](https://github.com/e-m-b-a/emba) | `c509f6651175` | not checked (exit code 0) |
| [pexoai/pexo-skills](https://github.com/pexoai/pexo-skills) | `f724267e45a0` | not checked (exit code 0) |
| [kejilion/sh](https://github.com/kejilion/sh) | `cd10a6be821a` | not checked (exit code 0) |
| [SamNet-dev/MTProxyMax](https://github.com/SamNet-dev/MTProxyMax) | `abb2a1db68fd` | not checked (exit code 0) |
| [scop/bash-completion](https://github.com/scop/bash-completion) | `db439a2c67ea` | not checked (exit code 0) |
| [replicatedhq/kURL](https://github.com/replicatedhq/kURL) | `757d1fb6d78f` | not checked (exit code 0) |
| [StressOzz/Zapret-Manager](https://github.com/StressOzz/Zapret-Manager) | `a0b855a2852b` | not checked (exit code 0) |
| [bioconda/bioconda-recipes](https://github.com/bioconda/bioconda-recipes) | `7a5d2bcb0c12` | not checked (exit code 0) |
| [centminmod/centminmod](https://github.com/centminmod/centminmod) | `4e7aec8585c6` | not checked (exit code 0) |
| [lavabit/robox](https://github.com/lavabit/robox) | `2b308999bda3` | not checked (exit code 0) |
| [Cloud-Wala-Banda/Labs-Solutions](https://github.com/Cloud-Wala-Banda/Labs-Solutions) | `74279e502b9f` | not checked (exit code 0) |
| [Dicklesworthstone/agentic_coding_flywheel_setup](https://github.com/Dicklesworthstone/agentic_coding_flywheel_setup) | `7c1967c83306` | not checked (exit code 0) |
| [zoddDev/dotfiles](https://github.com/zoddDev/dotfiles) | `01fa9923f5d8` | not checked (exit code 0) |
| [Gentleman-Programming/Gentleman.Dots](https://github.com/Gentleman-Programming/Gentleman.Dots) | `59aee785989c` | not checked (exit code 0) |
| [dragoonDorise/EmuDeck](https://github.com/dragoonDorise/EmuDeck) | `d181675eb9ab` | not checked (exit code 0) |
| [Chachamaru127/claude-code-harness](https://github.com/Chachamaru127/claude-code-harness) | `aeb665e8cc42` | not checked (exit code 0) |
| [linuxeye/lnmp](https://github.com/linuxeye/lnmp) | `3b4dff6ae362` | not checked (exit code 0) |
| [alexbelgium/hassio-addons](https://github.com/alexbelgium/hassio-addons) | `285495acb859` | not checked (exit code 0) |
| [matryer/xbar-plugins](https://github.com/matryer/xbar-plugins) | `44180ccde937` | not checked (exit code 0) |
| [oneinstack/oneinstack](https://github.com/oneinstack/oneinstack) | `fa0995bd466b` | not checked (exit code 0) |
| [2dust/v2rayN](https://github.com/2dust/v2rayN) | `931f5efebd99` | PASS (exit code 0) |
| [Unity-Technologies/HLODSystem](https://github.com/Unity-Technologies/HLODSystem) | `04be7e86357c` | PASS (exit code 0) |
| [jellyfin/jellyfin](https://github.com/jellyfin/jellyfin) | `8cee3f045c1e` | PASS (exit code 0) |
| [AutoDarkMode/Windows-Auto-Night-Mode](https://github.com/AutoDarkMode/Windows-Auto-Night-Mode) | `d1d8e24c5866` | PASS (exit code 0) |
| [shadowsocks/shadowsocks-windows](https://github.com/shadowsocks/shadowsocks-windows) | `891d971682ee` | PASS (exit code 0) |
| [MahApps/MahApps.Metro](https://github.com/MahApps/MahApps.Metro) | `9466e8acd965` | PASS (exit code 0) |
| [PowerShell/PowerShell](https://github.com/PowerShell/PowerShell) | `fbf6e0988d65` | PASS (exit code 0) |
| [restsharp/RestSharp](https://github.com/restsharp/RestSharp) | `6da3160c6a20` | PASS (exit code 0) |
| [files-community/Files](https://github.com/files-community/Files) | `b36fcbd50f8f` | PASS (exit code 0) |
| [lepoco/wpfui](https://github.com/lepoco/wpfui) | `35eae0e69756` | PASS (exit code 0) |
| [ShareX/ShareX](https://github.com/ShareX/ShareX) | `9a806cad31da` | PASS (exit code 0) |
| [FluentValidation/FluentValidation](https://github.com/FluentValidation/FluentValidation) | `5903fa65863e` | PASS (exit code 0) |
| [huiyadanli/RevokeMsgPatcher](https://github.com/huiyadanli/RevokeMsgPatcher) | `b34c243a46b5` | PASS (exit code 0) |
| [bchavez/Bogus](https://github.com/bchavez/Bogus) | `6ece18c5c226` | PASS (exit code 0) |
| [dotnet/aspnetcore](https://github.com/dotnet/aspnetcore) | `a9f154a72dfa` | PASS (exit code 0) |
| [Perfare/Il2CppDumper](https://github.com/Perfare/Il2CppDumper) | `4741d46ba9cd` | PASS (exit code 0) |
| [EasyHttp/EasyHttp](https://github.com/EasyHttp/EasyHttp) | `dab39a59e113` | PASS (exit code 0) |
| [dotnet/yarp](https://github.com/dotnet/yarp) | `ce1321f90776` | PASS (exit code 0) |
| [linvi/tweetinvi](https://github.com/linvi/tweetinvi) | `c2dd628e9986` | PASS (exit code 0) |
| [iOfficeAI/OfficeCLI](https://github.com/iOfficeAI/OfficeCLI) | `95b66e3392a3` | PASS (exit code 0) |
| [felixse/FluentTerminal](https://github.com/felixse/FluentTerminal) | `4917b5f2a5fa` | PASS (exit code 0) |
| [k1tbyte/Wand-Enhancer](https://github.com/k1tbyte/Wand-Enhancer) | `e8aecad4f9ea` | PASS (exit code 0) |
| [LibreHardwareMonitor/LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor) | `1c8a1456d1c8` | PASS (exit code 0) |
| [DevToys-app/DevToys](https://github.com/DevToys-app/DevToys) | `2dbbc8aa5949` | PASS (exit code 0) |
| [reactiveui/refit](https://github.com/reactiveui/refit) | `3cd68cddec33` | PASS (exit code 0) |
| [inthehand/32feet](https://github.com/inthehand/32feet) | `7c742b2397dc` | PASS (exit code 0) |
| [AvaloniaUI/Avalonia](https://github.com/AvaloniaUI/Avalonia) | `7deedaadc759` | PASS (exit code 0) |
| [gibbed/SteamAchievementManager](https://github.com/gibbed/SteamAchievementManager) | `de8b71048a0c` | PASS (exit code 0) |
| [ClassicDIY/ModbusTool](https://github.com/ClassicDIY/ModbusTool) | `eede3f3a26d7` | PASS (exit code 0) |
| [microsoft/calculator](https://github.com/microsoft/calculator) | `e6b8a4e94b5a` | PASS (exit code 0) |
| [git-ecosystem/git-credential-manager](https://github.com/git-ecosystem/git-credential-manager) | `ccf360b6c02f` | PASS (exit code 0) |
| [microsoft/semantic-kernel](https://github.com/microsoft/semantic-kernel) | `954afe44d358` | PASS (exit code 0) |
| [litedb-org/LiteDB](https://github.com/litedb-org/LiteDB) | `b3c440623190` | PASS (exit code 0) |
| [reactiveui/splat](https://github.com/reactiveui/splat) | `b87b8aedb087` | PASS (exit code 0) |
| [BeyondDimension/SteamTools](https://github.com/BeyondDimension/SteamTools) | `b082fbd3b738` | PASS (exit code 0) |
| [SignalR/SignalR](https://github.com/SignalR/SignalR) | `37b5a2db9682` | PASS (exit code 0) |
| [andydbc/HologramShader](https://github.com/andydbc/HologramShader) | `45177a182edb` | PASS (exit code 0) |
| [NickeManarin/ScreenToGif](https://github.com/NickeManarin/ScreenToGif) | `a4d0a67c2131` | PASS (exit code 0) |
| [HenJigg/wpf-abp](https://github.com/HenJigg/wpf-abp) | `fa83dae95acb` | PASS (exit code 0) |
| [RayWangQvQ/BiliBiliToolPro](https://github.com/RayWangQvQ/BiliBiliToolPro) | `b7fa477e547f` | PASS (exit code 0) |
| [Unity-Technologies/UnityPlayground](https://github.com/Unity-Technologies/UnityPlayground) | `1784663d1790` | PASS (exit code 0) |
| [icsharpcode/ILSpy](https://github.com/icsharpcode/ILSpy) | `296f786ddcf8` | PASS (exit code 0) |
| [aritchie/userdialogs](https://github.com/aritchie/userdialogs) | `9325592beca7` | PASS (exit code 0) |
| [QL-Win/QuickLook](https://github.com/QL-Win/QuickLook) | `fb6c56d74a74` | PASS (exit code 0) |
| [nilaoda/N_m3u8DL-RE](https://github.com/nilaoda/N_m3u8DL-RE) | `739eb8572d8a` | PASS (exit code 0) |
| [aspnet/AspNetKatana](https://github.com/aspnet/AspNetKatana) | `096e22505b42` | PASS (exit code 0) |
| [BepInEx/BepInEx](https://github.com/BepInEx/BepInEx) | `dbc82f05b8ea` | PASS (exit code 0) |
| [LykosAI/StabilityMatrix](https://github.com/LykosAI/StabilityMatrix) | `3e85ca63da18` | PASS (exit code 0) |
| [codeproject/CodeProject.AI-Server](https://github.com/codeproject/CodeProject.AI-Server) | `e3468c831b16` | PASS (exit code 0) |
| [BCUninstaller/Bulk-Crap-Uninstaller](https://github.com/BCUninstaller/Bulk-Crap-Uninstaller) | `30da609384c9` | PASS (exit code 0) |
| [AssetRipper/AssetRipper](https://github.com/AssetRipper/AssetRipper) | `f60b38cc3726` | PASS (exit code 0) |
| [sbroenne/mcp-server-excel](https://github.com/sbroenne/mcp-server-excel) | `f5914b6244cd` | PASS (exit code 0) |
| [QuantConnect/Lean](https://github.com/QuantConnect/Lean) | `58c3d0e53eae` | PASS (exit code 0) |
| [BornToBeRoot/NETworkManager](https://github.com/BornToBeRoot/NETworkManager) | `261e9f9202bd` | PASS (exit code 0) |
| [GtkSharp/GtkSharp](https://github.com/GtkSharp/GtkSharp) | `c01f5f97d0a0` | PASS (exit code 0) |
| [ntdevlabs/tiny11builder](https://github.com/ntdevlabs/tiny11builder) | `38f7ab6b1f17` | PASS (exit code 0) |
| [JeffreySu/WeiXinMPSDK](https://github.com/JeffreySu/WeiXinMPSDK) | `622fd511e2df` | PASS (exit code 0) |
| [2881099/FreeRedis](https://github.com/2881099/FreeRedis) | `b685beb08c4e` | PASS (exit code 0) |
| [STranslate/STranslate](https://github.com/STranslate/STranslate) | `22eb74a685b7` | PASS (exit code 0) |
| [Group3r/Group3r](https://github.com/Group3r/Group3r) | `3c4911ed65e0` | PASS (exit code 0) |
| [ThreeMammals/Ocelot](https://github.com/ThreeMammals/Ocelot) | `d7ca7dbefbe3` | PASS (exit code 0) |
| [kevin-montrose/Sigil](https://github.com/kevin-montrose/Sigil) | `186afec71682` | PASS (exit code 0) |
| [Mimetis/Dotmim.Sync](https://github.com/Mimetis/Dotmim.Sync) | `f4378baac80c` | PASS (exit code 0) |
| [gitextensions/gitextensions](https://github.com/gitextensions/gitextensions) | `232ffdc6f359` | PASS (exit code 0) |
| [ical-org/ical.net](https://github.com/ical-org/ical.net) | `a22257038d48` | PASS (exit code 0) |
| [BluePointLilac/ContextMenuManager](https://github.com/BluePointLilac/ContextMenuManager) | `55507155dd8e` | PASS (exit code 0) |
| [ZyperWave/ZyperWinOptimize](https://github.com/ZyperWave/ZyperWinOptimize) | `d20e78bbd906` | PASS (exit code 0) |
| [BlogEngine/BlogEngine.NET](https://github.com/BlogEngine/BlogEngine.NET) | `95c84261ed94` | PASS (exit code 0) |
| [lively-community/lively](https://github.com/lively-community/lively) | `bbffe033a85e` | PASS (exit code 0) |
| [reactiveui/ReactiveUI](https://github.com/reactiveui/ReactiveUI) | `8e5f72ad1b46` | PASS (exit code 0) |
| [wudixiaop/ShaderlabVS](https://github.com/wudixiaop/ShaderlabVS) | `e8c78b16c92e` | PASS (exit code 0) |
| [V1ck3s/octo-fiesta](https://github.com/V1ck3s/octo-fiesta) | `fe01a582e9fa` | PASS (exit code 0) |
| [TGSAN/CMWTAT_Digital_Edition](https://github.com/TGSAN/CMWTAT_Digital_Edition) | `db2ff03fbf6e` | PASS (exit code 0) |
| [maximmax42/Discord-CustomRP](https://github.com/maximmax42/Discord-CustomRP) | `a9400c0a27f4` | PASS (exit code 0) |
| [ppy/osu](https://github.com/ppy/osu) | `64c6aab946ed` | PASS (exit code 0) |
| [beeradmoore/dlss-swapper](https://github.com/beeradmoore/dlss-swapper) | `fa60fdb6c2df` | PASS (exit code 0) |
| [babalae/better-genshin-impact](https://github.com/babalae/better-genshin-impact) | `5d99958ea5c9` | PASS (exit code 0) |
| [EllanJiang/StarForce](https://github.com/EllanJiang/StarForce) | `d4ce803353f8` | PASS (exit code 0) |
| [hellzerg/optimizer](https://github.com/hellzerg/optimizer) | `ca1b76381bb2` | PASS (exit code 0) |
| [romanvht/ByeDPIManager](https://github.com/romanvht/ByeDPIManager) | `cab497c91f3d` | PASS (exit code 0) |
| [TheAlgorithms/C-Sharp](https://github.com/TheAlgorithms/C-Sharp) | `6d3b02a6b026` | PASS (exit code 0) |
| [TheAxelander/OpenBudgeteer](https://github.com/TheAxelander/OpenBudgeteer) | `48eba0855d63` | PASS (exit code 0) |
| [PixiEditor/PixiEditor](https://github.com/PixiEditor/PixiEditor) | `14e9caadfa5f` | PASS (exit code 0) |
| [uholeschak/ediabaslib](https://github.com/uholeschak/ediabaslib) | `1088e16800f1` | PASS (exit code 0) |
| [DapperLib/Dapper](https://github.com/DapperLib/Dapper) | `050288cf5c18` | PASS (exit code 0) |
| [SixLabors/ImageSharp](https://github.com/SixLabors/ImageSharp) | `c6708863a809` | PASS (exit code 0) |
| [CoplayDev/unity-mcp](https://github.com/CoplayDev/unity-mcp) | `19b66ecef4ac` | PASS (exit code 0) |
| [SebLague/Clouds](https://github.com/SebLague/Clouds) | `fcc997c40d36` | PASS (exit code 0) |
| [Orbmu2k/nvidiaProfileInspector](https://github.com/Orbmu2k/nvidiaProfileInspector) | `7864606ed1ea` | PASS (exit code 0) |
| [nilaoda/N_m3u8DL-CLI](https://github.com/nilaoda/N_m3u8DL-CLI) | `985f6e57c33d` | PASS (exit code 0) |
| [valheimPlus/ValheimPlus](https://github.com/valheimPlus/ValheimPlus) | `24fd70709f5b` | PASS (exit code 0) |
| [CCob/BeaconEye](https://github.com/CCob/BeaconEye) | `ab2622d505d5` | PASS (exit code 0) |
| [misprit7/WireHead](https://github.com/misprit7/WireHead) | `e6009d010ca5` | PASS (exit code 0) |
| [mob-sakai/ParticleEffectForUGUI](https://github.com/mob-sakai/ParticleEffectForUGUI) | `d3d52f0ba9ef` | PASS (exit code 0) |
| [frgnca/AudioDeviceCmdlets](https://github.com/frgnca/AudioDeviceCmdlets) | `26d08d30e9d8` | PASS (exit code 0) |
| [slipster216/VertexPaint](https://github.com/slipster216/VertexPaint) | `4a5335dca308` | PASS (exit code 0) |
| [VedalAI/neuro-sdk](https://github.com/VedalAI/neuro-sdk) | `3957516556cf` | PASS (exit code 0) |
| [dbrizov/NaughtyAttributes](https://github.com/dbrizov/NaughtyAttributes) | `577d0dcbff8b` | PASS (exit code 0) |
| [OndrejNepozitek/Edgar-Unity](https://github.com/OndrejNepozitek/Edgar-Unity) | `15426945e47b` | PASS (exit code 0) |
| [Unity-Technologies/ProjectTinySamples](https://github.com/Unity-Technologies/ProjectTinySamples) | `1a807f7eb4fe` | PASS (exit code 0) |
| [keystonejs/keystone](https://github.com/keystonejs/keystone) | `c34ec685c3af` | not checked (exit code 0) |
| [open-slide/open-slide](https://github.com/open-slide/open-slide) | `30b9f7f93fbb` | not checked (exit code 0) |
| [usekaneo/kaneo](https://github.com/usekaneo/kaneo) | `e46680d28a00` | not checked (exit code 0) |
| [vercel/next.js](https://github.com/vercel/next.js) | `0173455ce606` | not checked (exit code 0) |
| [shadcn-ui/ui](https://github.com/shadcn-ui/ui) | `0e5b2e621a9e` | not checked (exit code 0) |
| [zuiidea/antd-admin](https://github.com/zuiidea/antd-admin) | `4dc473ba5563` | not checked (exit code 0) |
| [react/create-react-app](https://github.com/react/create-react-app) | `6254386531d2` | not checked (exit code 0) |
| [mui/material-ui](https://github.com/mui/material-ui) | `4ee439010d64` | not checked (exit code 0) |
| [margelo/react-native-vision-camera](https://github.com/margelo/react-native-vision-camera) | `d54fc486c3a9` | not checked (exit code 0) |
| [ChatGPTNextWeb/NextChat](https://github.com/ChatGPTNextWeb/NextChat) | `1d3dc3315129` | not checked (exit code 0) |
| [pmndrs/use-gesture](https://github.com/pmndrs/use-gesture) | `c779631aa059` | not checked (exit code 0) |
| [Ovyerus/prismaliser](https://github.com/Ovyerus/prismaliser) | `b08a906e6c19` | not checked (exit code 0) |
| [meta/docusaurus](https://github.com/meta/docusaurus) | `343097822317` | not checked (exit code 0) |
| [aws-amplify/amplify-js](https://github.com/aws-amplify/amplify-js) | `c08112f4b821` | not checked (exit code 0) |
| [makeplane/plane](https://github.com/makeplane/plane) | `723bb178f97b` | not checked (exit code 0) |
| [projectstorm/react-diagrams](https://github.com/projectstorm/react-diagrams) | `cd3bdd119376` | not checked (exit code 0) |
| [SyntaxUI/syntaxui](https://github.com/SyntaxUI/syntaxui) | `322491934c9e` | not checked (exit code 0) |
| [miurla/morphic](https://github.com/miurla/morphic) | `59e2be2445fe` | not checked (exit code 0) |
| [tldraw/signia](https://github.com/tldraw/signia) | `b55c1ec1349d` | not checked (exit code 0) |
| [tldraw/tldraw](https://github.com/tldraw/tldraw) | `9a831f6d9ebc` | not checked (exit code 0) |
| [maotoumao/MusicFreeDesktop](https://github.com/maotoumao/MusicFreeDesktop) | `f3b526a6c1ea` | not checked (exit code 0) |
| [ayastreb/money-tracker](https://github.com/ayastreb/money-tracker) | `4af70cff39f4` | not checked (exit code 0) |
| [TanStack/query](https://github.com/TanStack/query) | `635aad6a95b0` | not checked (exit code 0) |
| [webstudio-is/webstudio](https://github.com/webstudio-is/webstudio) | `726b288a3e20` | not checked (exit code 0) |
| [victoralvesf/aonsoku](https://github.com/victoralvesf/aonsoku) | `13343e35a7d5` | not checked (exit code 0) |
| [fireproof-storage/fireproof](https://github.com/fireproof-storage/fireproof) | `7de16b1da7d9` | not checked (exit code 0) |
| [benawad/dogehouse](https://github.com/benawad/dogehouse) | `584055ad407b` | not checked (exit code 0) |
| [reactive-resume/reactive-resume](https://github.com/reactive-resume/reactive-resume) | `88b337550eb5` | not checked (exit code 0) |
| [xitanggg/open-resume](https://github.com/xitanggg/open-resume) | `4f8255a2c763` | not checked (exit code 0) |
| [payloadcms/payload](https://github.com/payloadcms/payload) | `432a2541a4c1` | not checked (exit code 0) |
| [radix-ui/themes](https://github.com/radix-ui/themes) | `1faff10ac26a` | not checked (exit code 0) |
| [OnsenUI/OnsenUI](https://github.com/OnsenUI/OnsenUI) | `82c5ff8ce1b8` | not checked (exit code 0) |
| [AykutSarac/jsoncrack.com](https://github.com/AykutSarac/jsoncrack.com) | `c30e379df2c3` | not checked (exit code 0) |
| [uber/react-vis](https://github.com/uber/react-vis) | `92e2af2eac82` | not checked (exit code 0) |
| [code-forge-io/react-router-devtools](https://github.com/code-forge-io/react-router-devtools) | `025a4c24d545` | not checked (exit code 0) |
| [prevwong/craft.js](https://github.com/prevwong/craft.js) | `23f44f3208eb` | not checked (exit code 0) |
| [chvin/react-tetris](https://github.com/chvin/react-tetris) | `89435b72f127` | not checked (exit code 0) |
| [react-cosmos/react-cosmos](https://github.com/react-cosmos/react-cosmos) | `47332e1273a4` | not checked (exit code 0) |
| [stackworx/formik-mui](https://github.com/stackworx/formik-mui) | `d65e4627b30c` | not checked (exit code 0) |
| [xyflow/xyflow](https://github.com/xyflow/xyflow) | `9635a064f9d4` | not checked (exit code 0) |
| [Gamote/lottie-react](https://github.com/Gamote/lottie-react) | `4205a49678c9` | not checked (exit code 0) |
| [omeralpi/shadcn-phone-input](https://github.com/omeralpi/shadcn-phone-input) | `0ea744fe5285` | not checked (exit code 0) |
| [react-toolbox/react-toolbox](https://github.com/react-toolbox/react-toolbox) | `799da6783853` | not checked (exit code 0) |
| [garmeeh/next-seo](https://github.com/garmeeh/next-seo) | `738ef7e774ee` | not checked (exit code 0) |
| [mat-sz/filedrop](https://github.com/mat-sz/filedrop) | `257b00a842c5` | not checked (exit code 0) |
| [markdoc/markdoc](https://github.com/markdoc/markdoc) | `635fb7631b04` | not checked (exit code 0) |
| [LottieFiles/dotlottie-web](https://github.com/LottieFiles/dotlottie-web) | `db3f9b19e8e5` | not checked (exit code 0) |
| [appbaseio/dejavu](https://github.com/appbaseio/dejavu) | `8b8f11f40cd6` | not checked (exit code 0) |
| [stoatchat/for-legacy-web](https://github.com/stoatchat/for-legacy-web) | `8acff5232725` | not checked (exit code 0) |
| [jaredpalmer/formik](https://github.com/jaredpalmer/formik) | `91475adbf335` | not checked (exit code 0) |
| [PanJiaChen/vue-element-admin](https://github.com/PanJiaChen/vue-element-admin) | `6858a9ad6748` | not checked (exit code 0) |
| [kiwiirc/kiwiirc](https://github.com/kiwiirc/kiwiirc) | `7345960f0da2` | not checked (exit code 0) |
| [bailicangdu/vue2-elm](https://github.com/bailicangdu/vue2-elm) | `b85ff0220366` | not checked (exit code 0) |
| [docmirror/dev-sidecar](https://github.com/docmirror/dev-sidecar) | `bf1d8986ae18` | not checked (exit code 0) |
| [JakHuang/form-generator](https://github.com/JakHuang/form-generator) | `c4e20ad59a55` | not checked (exit code 0) |
| [zxwk1998/vue-admin-better](https://github.com/zxwk1998/vue-admin-better) | `b02834b2dd91` | not checked (exit code 0) |
| [Moonvy/OpenPromptStudio](https://github.com/Moonvy/OpenPromptStudio) | `707b6e5d3d02` | not checked (exit code 0) |
| [vueComponent/ant-design-vue-pro](https://github.com/vueComponent/ant-design-vue-pro) | `616df9e063a4` | not checked (exit code 0) |
| [getgridea/gridea](https://github.com/getgridea/gridea) | `48e4ab573bfa` | not checked (exit code 0) |
| [woai3c/visual-drag-demo](https://github.com/woai3c/visual-drag-demo) | `7b2f0b263527` | not checked (exit code 0) |
| [GavinZhuLei/vue-form-making](https://github.com/GavinZhuLei/vue-form-making) | `acec212b77b5` | not checked (exit code 0) |
| [HoshinoSuzumi/CTFever](https://github.com/HoshinoSuzumi/CTFever) | `3c1d26120a52` | not checked (exit code 0) |
| [lensh/vue-qq](https://github.com/lensh/vue-qq) | `5ad309829aaf` | not checked (exit code 0) |
| [elunez/eladmin-web](https://github.com/elunez/eladmin) | `6e20207bbaf9` | not checked (exit code 0) |
| [pearmini/colorfu](https://github.com/pearmini/colorfu) | `3ab8947e27c4` | not checked (exit code 0) |
| [ymm-tech/gods-pen](https://github.com/ymm-tech/gods-pen) | `c1c18ada8ff0` | not checked (exit code 0) |
| [zhengguorong/h5maker](https://github.com/zhengguorong/h5maker) | `d375d3a9862c` | not checked (exit code 0) |
| [iamdarcy/hioshop-admin](https://github.com/iamdarcy/hioshop-admin) | `4b181c5a6982` | not checked (exit code 0) |
| [herozhou/vue-framework-wz](https://github.com/herozhou/vue-framework-wz) | `c500d578ef81` | not checked (exit code 0) |
| [myliang/fish-ui](https://github.com/myliang/fish-ui) | `422559409192` | not checked (exit code 0) |
| [umicro/uView](https://github.com/umicro/uView) | `1c73d473e15d` | not checked (exit code 0) |
| [wdlhao/vue2-element-touzi-admin](https://github.com/wdlhao/vue2-element-touzi-admin) | `7a73cd93e5e3` | not checked (exit code 0) |
| [alaboshu/alaweb](https://github.com/alaboshu/alaweb) | `bbc6e616d538` | not checked (exit code 0) |
| [Simon-He95/markstream-vue](https://github.com/Simon-He95/markstream-vue) | `0d7d8cd446f3` | not checked (exit code 0) |
| [chiflix/splayerx](https://github.com/chiflix/splayerx) | `032efcc9924c` | not checked (exit code 0) |
| [KlausSchaefers/quant-ux](https://github.com/KlausSchaefers/quant-ux) | `661e29b216f2` | not checked (exit code 0) |
| [xiaozhu188/electron-vue-cloud-music](https://github.com/xiaozhu188/electron-vue-cloud-music) | `f911e765fd56` | not checked (exit code 0) |
| [mainsail-crew/mainsail](https://github.com/mainsail-crew/mainsail) | `ff70ceb3c49a` | not checked (exit code 0) |
| [tuandm/laravue](https://github.com/tuandm/laravue) | `b56ec7526e47` | not checked (exit code 0) |
| [hua1995116/musiccloudWebapp](https://github.com/hua1995116/musiccloudWebapp) | `3522f6c28610` | not checked (exit code 0) |
| [vform666/variant-form](https://github.com/vform666/variant-form) | `24e62c360bab` | not checked (exit code 0) |
| [Exrick/xboot-front](https://github.com/Exrick/xboot-front) | `fb933de4c592` | not checked (exit code 0) |
| [webmobiledev/vue-tradingview](https://github.com/webmobiledev/vue-tradingview) | `0c22802ad4b6` | not checked (exit code 0) |
| [fluidd-core/fluidd](https://github.com/fluidd-core/fluidd) | `0ffcd7f2ca66` | not checked (exit code 0) |
| [a54552239/pearProject](https://github.com/a54552239/pearProject) | `900c02bc8719` | not checked (exit code 0) |
| [umicro/uView2.0](https://github.com/umicro/uView2.0) | `e5649b708bb5` | not checked (exit code 0) |
| [stavyan/TinyShop-UniApp](https://github.com/stavyan/TinyShop-UniApp) | `c0ed622beb2b` | not checked (exit code 0) |
| [N3-components/N3-components](https://github.com/N3-components/N3-components) | `6c65c408a90c` | not checked (exit code 0) |
| [gongfuxiang/shopxo-uniapp](https://github.com/gongfuxiang/shopxo-uniapp) | `a3b04daeef9a` | not checked (exit code 0) |
| [gooking/uni-app-mall](https://github.com/gooking/uni-app-mall) | `56f3dcfda3c8` | not checked (exit code 0) |
| [dcloudio/uni-admin](https://github.com/dcloudio/uni-admin) | `2a865af27bce` | not checked (exit code 0) |
| [HolodexNet/Holodex](https://github.com/HolodexNet/Holodex) | `8c6d0dacbe93` | not checked (exit code 0) |
| [FXLP/MarkTool](https://github.com/FXLP/MarkTool) | `0d2f77de4d40` | not checked (exit code 0) |
| [ITmonkey-cn/shopro-uniapp](https://github.com/ITmonkey-cn/shopro-uniapp) | `cc2ed389b9d7` | not checked (exit code 0) |
| [auto-i18n/auto-i18n-translation-plugins](https://github.com/auto-i18n/auto-i18n-translation-plugins) | `09cd872214d3` | not checked (exit code 0) |
| [MegEngine/MegSpot](https://github.com/MegEngine/MegSpot) | `2d0e05e116ad` | not checked (exit code 0) |
| [Akryum/guijs](https://github.com/Akryum/guijs) | `a3b0f92c4c3a` | not checked (exit code 0) |
| [SNFocus/approvalFlow](https://github.com/SNFocus/approvalFlow) | `1913b41941c1` | not checked (exit code 0) |
| [ClickerMonkey/dayspan-vuetify](https://github.com/ClickerMonkey/dayspan-vuetify) | `842c66a7cc3f` | not checked (exit code 0) |
| [Tucsky/aggr](https://github.com/Tucsky/aggr) | `41c1609ea3ac` | not checked (exit code 0) |
| [galaxy-s10/billd-desk](https://github.com/galaxy-s10/billd-desk) | `9212de860f0d` | not checked (exit code 0) |
| [zouzhibin/zb-admin](https://github.com/zouzhibin/zb-admin) | `10ac76648902` | not checked (exit code 0) |
| [CorentinTh/it-tools](https://github.com/CorentinTh/it-tools) | `d505845f918e` | not checked (exit code 0) |
| [readpage/undraw-ui](https://github.com/readpage/undraw-ui) | `f7fe6b657cf6` | not checked (exit code 0) |
| [jiangrui1994/CloudSaver](https://github.com/jiangrui1994/CloudSaver) | `672cc48ab656` | not checked (exit code 0) |
| [dromara/go-view](https://github.com/dromara/go-view) | `7d88704d9c18` | not checked (exit code 0) |
| [Hiram-Wong/zyfun](https://github.com/Hiram-Wong/zyfun) | `ffba0e2c8b72` | not checked (exit code 0) |
| [quasarframework/quasar](https://github.com/quasarframework/quasar) | `7de7b9f8fd64` | not checked (exit code 0) |
| [snapshot-labs/snapshot-v1](https://github.com/snapshot-labs/snapshot-v1) | `15f515c4e36d` | not checked (exit code 0) |
| [HalseySpicy/Geeker-Admin](https://github.com/HalseySpicy/Geeker-Admin) | `ad08fdd1c08b` | not checked (exit code 0) |
| [youzan/vant](https://github.com/youzan/vant) | `7cc499279866` | not checked (exit code 0) |
| [thinkgem/jeesite](https://github.com/thinkgem/jeesite) | `ba594847585c` | not checked (exit code 0) |
| [FreeTubeApp/FreeTube](https://github.com/FreeTubeApp/FreeTube) | `efa0915df12e` | not checked (exit code 0) |
| [romainsimon/uisfx](https://github.com/romainsimon/uisfx) | `9950fe66f993` | not checked (exit code 0) |
| [vueuse/vueuse](https://github.com/vueuse/vueuse) | `6680e578f149` | not checked (exit code 0) |
| [HuLaSpark/HuLa](https://github.com/HuLaSpark/HuLa) | `0ce2a98ddf29` | not checked (exit code 0) |
| [antfu-collective/icones](https://github.com/antfu-collective/icones) | `02fd287a36d4` | not checked (exit code 0) |
| [AutomaApp/automa](https://github.com/AutomaApp/automa) | `a4cbe34a60c9` | not checked (exit code 0) |
| [BaudDance/SerialAssistant](https://github.com/BaudDance/SerialAssistant) | `23892f4bd0af` | not checked (exit code 0) |
| [MoeKoeMusic/MoeKoeMusic](https://github.com/MoeKoeMusic/MoeKoeMusic) | `6be8e5c201ee` | not checked (exit code 0) |
| [lin-xin/vue-manage-system](https://github.com/lin-xin/vue-manage-system) | `6a7019ec1a74` | not checked (exit code 0) |
| [VueTorrent/VueTorrent](https://github.com/VueTorrent/VueTorrent) | `766974a709d5` | not checked (exit code 0) |
| [yangzongzhuan/RuoYi-Vue3](https://github.com/yangzongzhuan/RuoYi-Vue3) | `3c2b70c30ff9` | not checked (exit code 0) |
| [lkw199711/smanga](https://github.com/lkw199711/smanga) | `73acb54d124c` | not checked (exit code 0) |
| [Datlyfe/jira_clone](https://github.com/Datlyfe/jira_clone) | `72c7a35b3679` | not checked (exit code 0) |
| [jd-opensource/nutui](https://github.com/jd-opensource/nutui) | `212c7c3af6d0` | not checked (exit code 0) |
| [newbee-ltd/newbee-mall-vue3-app](https://github.com/newbee-ltd/newbee-mall-vue3-app) | `07740cba11c2` | not checked (exit code 0) |
| [elk-zone/elk](https://github.com/elk-zone/elk) | `ff32c55e5f1f` | not checked (exit code 0) |
| [doocs/md](https://github.com/doocs/md) | `80b43d495bf5` | not checked (exit code 0) |
| [x007xyz/flycut](https://github.com/x007xyz/flycut) | `8071cf7c9969` | not checked (exit code 0) |
| [jekip/naive-ui-admin](https://github.com/jekip/naive-ui-admin) | `c9db4cde4472` | not checked (exit code 0) |
| [macrozheng/mall-admin-web](https://github.com/macrozheng/mall-admin-web) | `81fc17e5a19f` | not checked (exit code 0) |
| [zyronon/TypeWords](https://github.com/zyronon/TypeWords) | `1bcc2a2c0a16` | not checked (exit code 0) |
| [EKKOLearnAI/ekko-studio](https://github.com/EKKOLearnAI/ekko-studio) | `f57b784f7c52` | not checked (exit code 0) |
| [october-coder/api-check](https://github.com/october-coder/api-check) | `b075d293a640` | not checked (exit code 0) |
| [homer-dashboard/homer](https://github.com/homer-dashboard/homer) | `b3f7fd87813c` | not checked (exit code 0) |
| [hslr-s/sun-panel](https://github.com/hslr-s/sun-panel) | `59831cedac62` | not checked (exit code 0) |
| [kaangiray26/geddit-app](https://github.com/kaangiray26/geddit-app) | `7eb5cc2499b4` | not checked (exit code 0) |
| [varletjs/varlet](https://github.com/varletjs/varlet) | `4d85d1582917` | not checked (exit code 0) |
| [kinopio-club/kinopio-client](https://github.com/kinopio-club/kinopio-client) | `32f601038ad3` | not checked (exit code 0) |
| [Hacker233/resume-design](https://github.com/Hacker233/resume-design) | `b87a87f8d8e9` | not checked (exit code 0) |
| [JosephusPaye/Keen-UI](https://github.com/JosephusPaye/Keen-UI) | `3348200acb23` | not checked (exit code 0) |
| [yudaocode/yudao-ui-admin-vue3](https://github.com/yudaocode/yudao-ui-admin-vue3) | `af5d4870b70e` | not checked (exit code 0) |
| [itq5/OpenClaw-Admin](https://github.com/itq5/OpenClaw-Admin) | `d722891ec634` | not checked (exit code 0) |
| [yenche123/liubai](https://github.com/yenche123/liubai) | `3dab83a16d34` | not checked (exit code 0) |
| [epicmaxco/vuestic-ui](https://github.com/epicmaxco/vuestic-ui) | `c5337ed8e7e2` | not checked (exit code 0) |
| [arco-design/arco-design-vue](https://github.com/arco-design/arco-design-vue) | `f5f403eba18c` | not checked (exit code 0) |
| [Simon-He95/markstream-vue](https://github.com/Simon-He95/markstream-vue) | `0d7d8cd446f3` | not checked (exit code 0) |
| [KunMoe/kun-galgame-forum](https://github.com/KunMoe/kun-galgame-forum) | `80cb39157edc` | not checked (exit code 0) |
| [staniel359/muffon](https://github.com/staniel359/muffon) | `f4eebf9af69b` | not checked (exit code 0) |
| [ChrisTitusTech/winutil](https://github.com/ChrisTitusTech/winutil) | `c335bb632b02` | PASS (exit code 0) |
| [javaht/claude-desktop-zh-cn](https://github.com/javaht/claude-desktop-zh-cn) | `b57e76e692bf` | PASS (exit code 0) |
| [Raphire/Win11Debloat](https://github.com/Raphire/Win11Debloat) | `53f62563ab4d` | PASS (exit code 0) |
| [TonF1917/claude-desktop-multiple-windows-different-api](https://github.com/TonF1917/claude-desktop-multiple-windows-different-api) | `cf384a3f9c08` | PASS (exit code 0) |
| [zhaoxuya520/reverse-skill](https://github.com/zhaoxuya520/reverse-skill) | `d3498a1ecd89` | PASS (exit code 0) |
| [Orange-Cyberdefense/GOAD](https://github.com/Orange-Cyberdefense/GOAD) | `74af01eb9916` | FAIL (exit code 0) |
| [dahlbyk/posh-git](https://github.com/dahlbyk/posh-git) | `bbc5ac380018` | PASS (exit code 0) |
| [JulianHayward/Azure-MG-Sub-Governance-Reporting](https://github.com/JulianHayward/Azure-MG-Sub-Governance-Reporting) | `7782ca4727b7` | PASS (exit code 0) |
| [ScoopInstaller/Scoop](https://github.com/ScoopInstaller/Scoop) | `fdd8f6a77e42` | PASS (exit code 0) |
| [SpotX-Official/SpotX](https://github.com/SpotX-Official/SpotX) | `33feb062c0c9` | PASS (exit code 0) |
| [Atlas-OS/Atlas](https://github.com/Atlas-OS/Atlas) | `b0b090c5ebb2` | PASS (exit code 0) |
| [hak5/usbrubberducky-payloads](https://github.com/hak5/usbrubberducky-payloads) | `4fa639fd0697` | PASS (exit code 0) |
| [RamblingCookieMonster/PowerShell](https://github.com/RamblingCookieMonster/PowerShell) | `cdf6cb570503` | FAIL (exit code 0) |
| [T0pCyber/hawk](https://github.com/T0pCyber/hawk) | `a44536f2b422` | PASS (exit code 0) |
| [zoicware/RemoveWindowsAI](https://github.com/zoicware/RemoveWindowsAI) | `21d7b1e1ac79` | PASS (exit code 0) |
| [actions/runner-images](https://github.com/actions/runner-images) | `3d8475659fdb` | PASS (exit code 0) |
| [danielbohannon/Invoke-DOSfuscation](https://github.com/danielbohannon/Invoke-DOSfuscation) | `6260f5b5848b` | PASS (exit code 0) |
| [microsoft/sql-server-samples](https://github.com/microsoft/sql-server-samples) | `7f0630c531f8` | PASS (exit code 0) |
| [samratashok/nishang](https://github.com/samratashok/nishang) | `d87229d21124` | PASS (exit code 0) |
| [danielbohannon/Invoke-Obfuscation](https://github.com/danielbohannon/Invoke-Obfuscation) | `f20e7f843edd` | FAIL (exit code 0) |
| [farag2/Sophia-Script-for-Windows](https://github.com/farag2/Sophia-Script-for-Windows) | `32402df98bda` | FAIL (exit code 0) |
| [itm4n/PrivescCheck](https://github.com/itm4n/PrivescCheck) | `cb5696cb2ffa` | PASS (exit code 0) |
| [Azure/Azure-Network-Security](https://github.com/Azure/Azure-Network-Security) | `1f98d7a10514` | PASS (exit code 0) |
| [rmbolger/Posh-ACME](https://github.com/rmbolger/Posh-ACME) | `f6a270ebe0ef` | PASS (exit code 0) |
| [microsoft/WindowsDeveloperConfig](https://github.com/microsoft/WindowsDeveloperConfig) | `f7d39831d7bf` | FAIL (exit code 0) |
| [pester/Pester](https://github.com/pester/Pester) | `3c2bdb56b5f2` | PASS (exit code 0) |
| [vinijmoura/Azure-DevOps](https://github.com/vinijmoura/Azure-DevOps) | `5c92c7d9c22a` | PASS (exit code 0) |
| [fleschutz/PowerShell](https://github.com/fleschutz/PowerShell) | `3b9b434757b0` | FAIL (exit code 0) |
| [dafthack/MailSniper](https://github.com/dafthack/MailSniper) | `855dc760eb42` | PASS (exit code 0) |
| [cyberark/SkyArk](https://github.com/cyberark/SkyArk) | `66b9cdfdeb60` | PASS (exit code 0) |
| [LuemmelSec/Pentest-Tools-Collection](https://github.com/LuemmelSec/Pentest-Tools-Collection) | `04f76068c094` | PASS (exit code 0) |
| [mattifestation/PowerShellArsenal](https://github.com/mattifestation/PowerShellArsenal) | `9149c29e8294` | PASS (exit code 0) |
| [devblackops/Terminal-Icons](https://github.com/devblackops/Terminal-Icons) | `46866e45a602` | PASS (exit code 0) |
| [lazywinadmin/PowerShell](https://github.com/lazywinadmin/PowerShell) | `521a4e94bec4` | PASS (exit code 0) |
| [cisagov/ScubaGear](https://github.com/cisagov/ScubaGear) | `bef0fa9993c0` | PASS (exit code 0) |
| [invictus-ir/Microsoft-Extractor-Suite](https://github.com/invictus-ir/Microsoft-Extractor-Suite) | `4bab62ca0bc0` | PASS (exit code 0) |
| [dataplat/dbatools](https://github.com/dataplat/dbatools) | `995ce7076360` | PASS (exit code 0) |
| [Al1ex/Pentest-tools](https://github.com/Al1ex/Pentest-tools) | `d42312cc6010` | FAIL (exit code 0) |
| [RedSiege/WMImplant](https://github.com/RedSiege/WMImplant) | `0ed3c3cba9c5` | PASS (exit code 0) |
| [NetSPI/PowerUpSQL](https://github.com/NetSPI/PowerUpSQL) | `7d73373b0751` | FAIL (exit code 0) |
| [FuzzySecurity/PowerShell-Suite](https://github.com/FuzzySecurity/PowerShell-Suite) | `720d8fe82396` | PASS (exit code 0) |
| [dfinke/ImportExcel](https://github.com/dfinke/ImportExcel) | `5387c061461c` | PASS (exit code 0) |
| [0x6d69636b/windows_hardening](https://github.com/0x6d69636b/windows_hardening) | `dc197bbd36f7` | PASS (exit code 0) |
| [Arjun-Ingole/hop](https://github.com/Arjun-Ingole/hop) | `631e2fee3b8d` | PASS (exit code 0) |
| [AzureAD/AzureADAssessment](https://github.com/AzureAD/AzureADAssessment) | `02c75dfcadcb` | PASS (exit code 0) |
| [rvrsh3ll/Misc-Powershell-Scripts](https://github.com/rvrsh3ll/Misc-Powershell-Scripts) | `6f23bb41f967` | PASS (exit code 0) |
| [AdrianVollmer/PowerHub](https://github.com/AdrianVollmer/PowerHub) | `6f95e625287e` | PASS (exit code 0) |
| [AutomatedLab/AutomatedLab](https://github.com/AutomatedLab/AutomatedLab) | `6ba7f55652b6` | FAIL (exit code 0) |
| [ahmedkhlief/Ninja](https://github.com/ahmedkhlief/Ninja) | `6d6d8adf3560` | PASS (exit code 0) |
| [PowerShellEmpire/PowerTools](https://github.com/PowerShellEmpire/PowerTools) | `b980b1384416` | FAIL (exit code 0) |
| [Micke-K/IntuneManagement](https://github.com/Micke-K/IntuneManagement) | `1bd21513584c` | PASS (exit code 0) |
| [nettitude/PoshC2](https://github.com/nettitude/PoshC2) | `44ed6c056bab` | PASS (exit code 0) |
| [Yamato-Security/WELA-deprecated](https://github.com/Yamato-Security/WELA-deprecated) | `3e3dae1af994` | PASS (exit code 0) |
| [admindroid-community/powershell-scripts](https://github.com/admindroid-community/powershell-scripts) | `8ebf35788fab` | PASS (exit code 0) |
| [LETHAL-FORENSICS/MemProcFS-Analyzer](https://github.com/LETHAL-FORENSICS/MemProcFS-Analyzer) | `b9cf0c0431dc` | PASS (exit code 0) |
| [MicrosoftDocs/Virtualization-Documentation](https://github.com/MicrosoftDocs/Virtualization-Documentation) | `eeb75d3b5a41` | FAIL (exit code 0) |
| [alanrenouf/vCheck-vSphere](https://github.com/alanrenouf/vCheck-vSphere) | `e248cf255757` | PASS (exit code 0) |
| [In3x0rabl3/OSEP](https://github.com/In3x0rabl3/OSEP) | `6a8cbfadfedb` | FAIL (exit code 0) |
| [scriptrunner/ActionPacks](https://github.com/scriptrunner/ActionPacks) | `0df054551bdc` | PASS (exit code 0) |
| [RainbowMiner/RainbowMiner](https://github.com/RainbowMiner/RainbowMiner) | `2ad22e24025b` | PASS (exit code 0) |
| [microsoft/ARI](https://github.com/microsoft/ARI) | `fc616d6f6fec` | PASS (exit code 0) |
| [microsoft/hve-core](https://github.com/microsoft/hve-core) | `9568b52ea42d` | PASS (exit code 0) |
| [d0nkeys/redteam](https://github.com/d0nkeys/redteam) | `d8ad2009a354` | PASS (exit code 0) |
| [FriendsOfMDT/PSD](https://github.com/FriendsOfMDT/PSD) | `d71e72523363` | PASS (exit code 0) |
| [Gerenios/AADInternals](https://github.com/Gerenios/AADInternals) | `13f207d9ec08` | PASS (exit code 0) |
| [davehull/Kansa](https://github.com/davehull/Kansa) | `64b6280caaf3` | PASS (exit code 0) |
| [LETHAL-FORENSICS/Microsoft-Analyzer-Suite](https://github.com/LETHAL-FORENSICS/Microsoft-Analyzer-Suite) | `70ef2e76e869` | PASS (exit code 0) |
| [GS-ZeroHook/ZeroHook](https://github.com/GS-ZeroHook/ZeroHook) | `80dc27b7a3b2` | PASS (exit code 0) |
| [soteria-security/365Inspect](https://github.com/soteria-security/365Inspect) | `2508e8bcbda1` | PASS (exit code 0) |
| [ios12checker/Windows-Maintenance-Tool](https://github.com/ios12checker/Windows-Maintenance-Tool) | `944dd5486b3e` | PASS (exit code 0) |
| [EvotecIT/Testimo](https://github.com/EvotecIT/Testimo) | `89feb1761178` | PASS (exit code 0) |
| [silverhack/monkey365](https://github.com/silverhack/monkey365) | `1175c657b909` | PASS (exit code 0) |
| [MSEndpointMgr/ConfigMgr](https://github.com/MSEndpointMgr/ConfigMgr) | `58095e6fc5a2` | PASS (exit code 0) |
| [Johnng007/Live-Forensicator](https://github.com/Johnng007/Live-Forensicator) | `dcbe2fe2316f` | PASS (exit code 0) |
| [microsoft/PowerShellForGitHub](https://github.com/microsoft/PowerShellForGitHub) | `fd4fa65f23ca` | PASS (exit code 0) |
| [microsoft/PowerStig](https://github.com/microsoft/PowerStig) | `efa8aec87925` | PASS (exit code 0) |
| [maurice-daly/DriverAutomationTool](https://github.com/maurice-daly/DriverAutomationTool) | `e83cdd5b7154` | PASS (exit code 0) |
| [microsoft/CSS-Exchange](https://github.com/microsoft/CSS-Exchange) | `70181db02b45` | PASS (exit code 0) |
| [maester365/maester](https://github.com/maester365/maester) | `ab3fcd0c2aa0` | PASS (exit code 0) |
| [comol/ai_rules_1c](https://github.com/comol/ai_rules_1c) | `e9b902b90b45` | PASS (exit code 0) |
| [nettitude/PoshC2_Old](https://github.com/nettitude/PoshC2_Old) | `4f7ed5e5c012` | PASS (exit code 0) |
| [Mr-Nlce/PCVR-Mods-Installer-Hub](https://github.com/Mr-Nlce/PCVR-Mods-Installer-Hub) | `2e9897ac1786` | PASS (exit code 0) |
| [directorcia/Office365](https://github.com/directorcia/Office365) | `9e3f8ab990b9` | PASS (exit code 0) |
| [CompassSecurity/EntraFalcon](https://github.com/CompassSecurity/EntraFalcon) | `5c2fec53d85e` | PASS (exit code 0) |
| [PowershellFrameworkCollective/psframework](https://github.com/PowershellFrameworkCollective/psframework) | `48143e5f5d57` | FAIL (exit code 0) |
| [rbalsleyMSFT/FFU](https://github.com/rbalsleyMSFT/FFU) | `1d07d77d74a1` | PASS (exit code 0) |
| [Set-OutlookSignatures/Set-OutlookSignatures](https://github.com/Set-OutlookSignatures/Set-OutlookSignatures) | `2c5213ba7f46` | PASS (exit code 0) |
| [potatoqualitee/kbupdate](https://github.com/potatoqualitee/kbupdate) | `dbd882571835` | PASS (exit code 0) |
| [dsccommunity/ActiveDirectoryDsc](https://github.com/dsccommunity/ActiveDirectoryDsc) | `aefea1eb339e` | PASS (exit code 0) |
| [dsccommunity/SqlServerDsc](https://github.com/dsccommunity/SqlServerDsc) | `fd4251dd9086` | PASS (exit code 0) |
| [vanvfields/Microsoft-365](https://github.com/vanvfields/Microsoft-365) | `6be47eaa4389` | PASS (exit code 0) |
| [rfennell/AzurePipelines](https://github.com/rfennell/AzurePipelines) | `800b7d2849f3` | PASS (exit code 0) |
| [NetSPI/PowerShell](https://github.com/NetSPI/PowerShell) | `b2baeefb3068` | PASS (exit code 0) |
| [WesleyWong420/OPSEC-Tradecraft](https://github.com/WesleyWong420/OPSEC-Tradecraft) | `20668482bd7d` | PASS (exit code 0) |
| [webmd-health-services/Carbon](https://github.com/webmd-health-services/Carbon) | `74785c9f4c60` | PASS (exit code 0) |
| [VirtualEngine/Lability](https://github.com/VirtualEngine/Lability) | `5faafeeccf22` | PASS (exit code 0) |
| [Azure-Samples/azure-files-samples](https://github.com/Azure-Samples/azure-files-samples) | `3e81e036ffbc` | PASS (exit code 0) |
| [pldmgg/misc-powershell](https://github.com/pldmgg/misc-powershell) | `744540fbc4b4` | PASS (exit code 0) |
| [azsk/DevOpsKit](https://github.com/azsk/DevOpsKit) | `7d15f52310c7` | PASS (exit code 0) |
| [microsoftgraph/entra-powershell](https://github.com/microsoftgraph/entra-powershell) | `06bafbbf0246` | PASS (exit code 0) |

## Audit sample

Each sample is deterministically stratified across participating languages and repositories with a per-repository cap, using a seed derived from the pinned commits.

Reviewer: agent. These are agent-reviewed false positive rates; a person can recheck every verdict in the verdicts file.

| Category | Sampled | Reviewed | False positives | False positive rate |
| --- | --- | --- | --- | --- |
| Source sets | 100 | 100 | 3 | 3.00% |
| Flagged lines | 100 | 88 | 10 | 11.36% |
| Orphan files | 100 | 100 | 79 | 79.00% |

### Source sets

Seed `450845187fcf2345`; 100 of 602395 Findings.

- `cfug/dio plugins/web_adapter/lib/src/adapter.dart production`
- `ntegrals/openbrowser packages/core/src/commands/types.ts production`
- `spf13/cobra command_test.go test`
- `HariSekhon/DevOps-Bash-tools aws/aws_ec2_ami_boot.sh production`
- `supabase/splinter test/sql/0004_no_primary_key.sql test`
- `rust-num/num-traits src/pow.rs production`
- `PHPOffice/PHPWord samples/index.php production`
- `jiaaro/pydub pydub/silence.py production`
- `gokadzev/Musify lib/services/windows_media_controls.dart production`
- `lobehub/lobe-vidol src/app/(backend)/middleware/auth/utils.ts production`
- `go-gorm/gorm tests/named_polymorphic_test.go test`
- `oneinstack/oneinstack include/tomcat-9.sh production`
- `theory/pgtap test/sql/matching.sql test`
- `rust-lang/rustup src/install.rs production`
- `vanilophp/framework src/Foundation/Listeners/CalculatePromotions.php production`
- `Ekultek/Zeus-Scanner lib/plugins/accellion.py production`
- `bostrot/wslmanager scripts/check_readme_translations.dart production`
- `Fission-AI/OpenSpec test/core/relationship-health.test.ts test`
- `google/pprof internal/driver/stacks.go production`
- `tw93/Mole bin/optimize.sh production`
- `marcingminski/sqlwatch SqlWatch.Monitor/Project.SqlWatch.Database/dbo/Views/vw_sqlwatch_report_fact_perf_os_schedulers.sql production`
- `matthiaskrgr/cargo-cache src/top_items/mod.rs production`
- `kanboard/kanboard app/Filter/TaskSwimlaneFilter.php production`
- `anthropics/skills skills/pptx/scripts/office/validators/base.py production`
- `harmonoid/harmonoid lib/features/user/user_button.dart production`
- `ChatGPTNextWeb/NextChat test/format-chunks.test.ts test`
- `caddyserver/caddy caddytest/integration/reverseproxy_upgrade_handlers_test.go test`
- `jedi4ever/veewee templates/ubuntu-12.10-server-i386-packages/cleanup.sh production`
- `powa-team/pg_qualstats pg_qualstats--2.0.4--2.1.0.sql production`
- `chenxiaolong/avbroot avbroot/src/cli/completion.rs production`
- `DesignPatternsPHP/DesignPatternsPHP Creational/Builder/CarBuilder.php production`
- `angr/angr angr/analyses/outliner/outliner.py production`
- `Canardoux/flutter_sound example/lib/soundEffect/sound_effect.dart production`
- `mattdelacdev/WOW spec/javascripts/libs/jquery.js production`
- `kubernetes-sigs/kubebuilder testdata/project-v4-multigroup/internal/controller/example.com/conditions.go test`
- `Danilop95/Proxmox-Enhanced-Configuration-Utility scripts/pecu_release_selector.sh production`
- `siqichen-usc/LeetCode-SQL-Summary Join/Simple-Join/184_Department_Highest_Salary.sql production`
- `fujiapple852/trippy crates/trippy-core/tests/sim/main.rs test`
- `pdepend/pdepend tests/resources/files/issues/002-041-resolve-qualified-type-names.php test`
- `langchain-ai/langchain libs/langchain/langchain_classic/agents/mrkl/base.py production`
- `jiangtian616/JHenTai lib/src/pages/read/layout/horizontal_list/horizontal_list_layout_state.dart production`
- `purifycss/purifycss src/SelectorFilter.js production`
- `fatedier/frp server/proxy/tcp.go production`
- `dockur/windows src/legacy.sh production`
- `babelfish-for-postgresql/babelfish_extensions test/JDBC/input/views/sys_dm_os_sys_info-vu-verify.sql test`
- `unionlabs/union cosmwasm/lightclient/bob/src/client.rs production`
- `aimeos/aimeos-laravel tests/Controller/BasketControllerTest.php test`
- `exo-explore/exo src/exo/worker/engines/mlx/models/deepseek_v41/model.py production`
- `sdegenaar/liquid_glass_widgets example/lib/demos/rtl_layout_demo.dart production`
- `OpenCut-app/OpenCut apps/web/src/components/ui/aspect-ratio.tsx production`
- `HoudiniGraphql/houdini packages/houdini-core/plugin/documents/walk_test.go test`
- `PeonPing/peon-ping scripts/ssh-focus.sh production`
- `xocolatl/periods sql/periods.sql production`
- `Nazariglez/notan crates/notan_draw/src/config.rs production`
- `Codeception/Codeception src/Codeception/Template/Api.php production`
- `ansible/ansible test/integration/targets/ansible-test-coverage/ansible_collections/ns/col/tests/unit/test_something.py test`
- `getlantern/lantern lib/core/widgets/spinner.dart production`
- `stablyai/orca src/main/native-chat/agent-session-journal/journal-domain-generation-reads.ts production`
- `safebucket/safebucket internal/configuration/providers.go production`
- `wnlen/clash-for-linux scripts/dev/check-subscription-download-failure.sh production`
- `mqttsnet/thinglinks thinglinks-cloud/thinglinks-public/thinglinks-tenant-datasource-init/src/main/resources/schema/TDengine/thinglinks_extend.sql production`
- `fwdai/rowel src-tauri/crates/broker/src/hub.rs production`
- `z-song/laravel-admin src/Widgets/ContainsForms.php production`
- `lovit/soynlp soynlp/pos/_news_pos.py production`
- `jesusrp98/spacex-go lib/models/dragon_vehicle.dart production`
- `oblador/react-native-animatable index.js production`
- `AlistGo/alist drivers/terabox/driver.go production`
- `kejilion/sh tw/kejilion.sh production`
- `tanelpoder/tpt-oracle pn.sql production`
- `Ruddle/Fomos bootloader/kernel/src/app.rs production`
- `pgrimaud/instagram-user-feed src/Instagram/Transport/JsonMediaDetailedByShortCodeDataFeed.php production`
- `pwr-Solaar/Solaar lib/solaar/ui/perkey/layouts/keyboard_jis.py production`
- `Davies-K/Taskez lib/widgets/AppLogo/app_logo.dart production`
- `anthropics/claude-code mods/diff/tests/fixtures/fetch-diff/rebase-merging.ts test`
- `evilmartians/lefthook internal/run/controller/utils/firstNonBlank.go production`
- `Eric86777/vps-tcp-tune net-tcp-tune.sh production`
- `postgis/h3-pg h3/sql/updates/h3--3.6.2--3.6.3.sql production`
- `vercel-labs/agent-browser cli/src/native/flow/http.rs production`
- `phpDocumentor/TypeResolver tests/unit/PseudoTypes/ClassStringTest.php test`
- `xonsh/xonsh xonsh/xonfig.py production`
- `btwld/fvm lib/src/services/flutter_service.dart production`
- `pastelsky/bundlephobia pages/trends/TrendsChartTooltip.tsx production`
- `real-web-world/hh-lol-prophet pkg/windows/user32.go production`
- `RetroPie/RetroPie-Setup scriptmodules/supplementary/resetromdirs.sh production`
- `oraclebase/dba monitoring/user_sessions.sql production`
- `napi-rs/napi-rs crates/napi/src/bindgen_runtime/type_tag.rs production`
- `osgochina/swoole-crontab src/admin/configs/test/db.php test`
- `unclecode/crawl4ai docs/md_v2/marketplace/backend/dummy_data.py production`
- `roughike/inKino core/test/viewmodels/theater_list_view_model_test.dart test`
- `webdriverio/webdriverio vitest.config.ts production`
- `gomodule/redigo redis/zpop_example_test.go test`
- `hex/claude-council scripts/providers/opencode.sh production`
- `rrg92/sqlserver-lib Audit/GetAuditReport.sql production`
- `EpicGames/lore lore-revision/tests/diff_walk_bench.rs test`
- `crater-invoice-inc/crater app/Space/RequirementsChecker.php production`
- `HKUDS/AutoAgent autoagent/tools/code_search.py production`
- `avdept/JellyBoxPlayer lib/src/presentation/widgets/lidarr_add_sheet.dart production`
- `react/react compiler/packages/babel-plugin-react-compiler/src/__tests__/fixtures/compiler/error.dont-hoist-inline-reference.js test`
- `tmc/langchaingo examples/openai-readme/openai-readme.go production`
- `RROrg/rr files/initrd/opt/rr/include/i18n.sh production`

### Flagged lines

Seed `450845187fcf2345`; 100 of 118838 Findings.

- `simolus3/drift sqlparser/lib/src/reader/tokenizer/token_source.dart:56 else-after-return`
- `aarzilli/nucular text.go:445 else-after-return`
- `matthiaskrgr/cargo-cache src/commands/query.rs:178 redundant-closure`
- `xonsh/xonsh xonsh/tools.py:2671 else-after-return`
- `BrowserBox/BrowserBox bbx.sh:2160 else-after-return`
- `rin-nas/postgresql-patterns-library DDL_log_to_table/do.4_views.sql:39 having-without-aggregate`
- `dingo/api src/Routing/Router.php:158 else-after-return`
- `gitkraken/vscode-gitlens scripts/contributions/whenParser.mts:1098 else-after-return`
- `chen08209/FlClash plugins/rust_api/lib/src/rust/frb_generated.dart:3899 else-after-return`
- `SpecterOps/AzureHound models/azure/function_app.go:48 else-after-return`
- `yuxino/Mimi shared/mimi-android-jni/src/runtime/contracts.rs:67 redundant-closure`
- `piglei/ai-vocabulary-builder voc_builder/infras/ai.py:140 else-after-return`
- `telekom-security/tpotce docker/tpotinit/dist/bin/deprecated/export_kibana-objects.sh:14 else-after-return`
- `pgspider/parquet_s3_fdw sql/17.0/parquet_s3_fdw_post.sql:1231 having-without-aggregate`
- `firefly-iii/firefly-iii app/Services/Internal/Update/JournalUpdateService.php:773 ternary-yields-boolean`
- `shadcn-ui/ui apps/v4/registry/bases/aria/blocks/preview/cards/bar-visualizer.tsx:235 else-after-return`
- `avdept/JellyBoxPlayer packages/audio_session/lib/src/core.dart:291 else-after-return`
- `gruntwork-io/terragrunt pkg/config/config.go:1632 if-else-returns-boolean`
- `jeremychone/rust-genai src/adapter/adapters/anthropic/ant_model.rs:132 else-after-return`
- `harlanhong/CVPR2022-DaGAN face-alignment/face_alignment/api.py:266 else-after-return`
- `getsentry/self-hosted _unit-test/migrate-pgbouncer-test.sh:190 else-after-return`
- `darold/pgFormatter t/pg-test-files/sql/collate.icu.utf8.sql:882 having-without-aggregate`
- `phpDocumentor/TypeResolver tests/benchmark/Assets/mpdf.php:2212 else-after-return`
- `vuejs/vue packages/server-renderer/src/optimizing-compiler/modules.ts:86 else-after-return`
- `alibaba/fish-redux lib/src/redux/connector.dart:61 else-after-return`
- `router-for-me/CLIProxyAPI internal/api/handlers/management/auth_files.go:1102 if-else-returns-boolean`
- `crossbeam-rs/crossbeam crossbeam-channel/tests/select.rs:1520 else-after-return`
- `D4Vinci/Scrapling scrapling/engines/_browsers/_stealth.py:162 else-after-return`
- `hex/claude-council scripts/providers/opencode.sh:159 else-after-return`
- `siqichen-usc/LeetCode-SQL-Summary Subquery/Simple-Subquery/614_Second_Degree_Follower.sql:4 having-without-aggregate`
- `coollabsio/coolify app/Actions/Server/InstallDocker.php:69 else-after-return`
- `appandflow/react-native-ease .yarn/releases/yarn-4.11.0.cjs:266 else-after-return`
- `roughike/inKino core/lib/src/redux/show/show_selectors.dart:28 else-after-return`
- `mark3labs/mcp-go mcp/headers.go:166 if-else-returns-boolean`
- `rtk-ai/rtk src/cmds/python/pytest_cmd.rs:144 else-after-return`
- `Kuaishou-OneRec/OpenOneRec verl_distillation/verl/utils/rendezvous/ray_backend.py:67 else-after-return`
- `zplug/zplug base/utils/git.zsh:77 else-after-return`
- `babelfish-for-postgresql/babelfish_extensions contrib/babelfishpg_tsql/sql/ownership.sql:684 or-chain-collapses-to-in`
- `sebastianbergmann/php-code-coverage tests/_files/source_without_namespace.php:15 ternary-yields-boolean`
- `anvaka/city-roads src/createOverlayManager.js:115 else-after-return`
- `bp74/StageXL lib/src/text/text_field.dart:279 else-after-return`
- `NyaaPantsu/nyaa utils/validator/user/functions.go:18 if-else-returns-boolean`
- `bbqsrc/cargo-ndk src/cargo.rs:95 redundant-closure`
- `poljar/weechat-matrix matrix/colors.py:465 else-after-return`
- `e-m-b-a/emba installer/I05_emba_docker_image_dl.sh:91 else-after-return`
- `OHDSI/Vocabulary-v5.0 LPD_Australia/archive/load_stage.sql:975 or-chain-collapses-to-in`
- `dompdf/dompdf tests/OutputTest/OutputTest.php:202 else-after-return`
- `joBr99/nspanel-lovelace-ui ioBroker/NsPanelTs.ts:3649 else-after-return`
- `liuchuancong/pure_live_TV lib/platforms/douyu/douyu_danmaku.dart:255 else-after-return`
- `kubernetes-sigs/kubebuilder docs/book/utils/litgo/literate.go:143 if-else-returns-boolean`
- `jpochyla/psst psst-gui/src/webapi/local.rs:395 else-after-return`
- `HypothesisWorks/hypothesis hypothesis/src/hypothesis/control.py:384 else-after-return`
- `spaceship-prompt/spaceship-prompt sections/haxe.zsh:31 redundant-exit-status-check`
- `pgspider/sqlite_fdw sql/14.12/extra/select_having.sql:66 having-without-aggregate`
- `opencart/opencart upload/system/library/cart/length.php:93 else-after-return`
- `evolus/pencil app/lib/widget/MapView.js:1816 if-else-returns-boolean`
- `felangel/bloc examples/flutter_todos/lib/todos_overview/view/todos_overview_page.dart:99 else-after-return`
- `alibaba/open-code-review internal/tool/code_search.go:287 if-else-returns-boolean`
- `vercel-labs/agent-browser cli/src/native/flow/hosts.rs:78 redundant-closure`
- `google-deepmind/sonnet sonnet/src/utils.py:253 else-after-return`
- `frankbria/ralph-claude-code lib/response_analyzer.sh:1263 else-after-return`
- `TexanInParis/Effective-SQL IBM DB2/Chapter 05/Listing 5.008.sql:10 having-without-aggregate`
- `bobthecow/psysh src/Configuration.php:2522 else-after-return`
- `Egonex-AI/Understand-Anything scripts/generate-large-graph.mjs:216 else-after-return`
- `appshubcc/Bettbox lib/common/media_unlock_checker.dart:315 else-after-return`
- `MHSanaei/3x-ui internal/web/service/tgbot/tgbot_router.go:963 else-after-return`
- `openai/codex codex-rs/tui/src/chatwidget/tests/exec_flow.rs:1674 redundant-closure`
- `FoundationAgents/MetaGPT metagpt/ext/aflow/scripts/optimizer_utils/experience_utils.py:80 else-after-return`
- `conversun/fnos-apps test/test-wizard.sh:22 else-after-return`
- `postgis/postgis regress/core/mvt.sql:374 or-chain-collapses-to-in`
- `digininja/DVWA vulnerabilities/captcha/source/low.php:33 else-after-return`
- `pastelsky/bundlephobia client/components/QuickStatsBar/QuickStatsBar.tsx:126 else-after-return`
- `appditto/natrium_wallet_flutter lib/model/wallet.dart:106 else-after-return`
- `gofiber/fiber req.go:631 if-else-returns-boolean`
- `typst/typst crates/typst-library/src/model/link.rs:394 else-after-return`
- `kennbroorg/iKy backend/modules/sherlock/sherlock_tasks.py:154 trailing-bare-return`
- `Cloud-Wala-Banda/Labs-Solutions Configuring and Viewing Cloud Audit Logs/shell.sh:25 legacy-backticks`
- `erikdarlingdata/DarlingData Install-All/DarlingData.sql:32816 having-without-aggregate`
- `livewire/livewire src/Features/SupportPageComponents/SupportPageComponents.php:189 else-after-return`
- `deepseek-ai/deepseek-harness vendor/schemastery/src/index.ts:870 else-after-return`
- `gskinnerTeam/flutter-wonderous-app lib/ui/common/controls/buttons.dart:82 else-after-return`
- `docker/compose cmd/compose/compose.go:244 else-after-return`
- `pkgxdev/pkgx crates/lib/src/utils.rs:15 else-after-return`
- `pymc-devs/pymc pymc/gp/cov.py:292 else-after-return`
- `attogram/bash-screensavers gallery/life/life.sh:48 redundant-exit-status-check`
- `microsoft/fhir-server src/Microsoft.Health.Fhir.SqlServer/Features/Schema/Migrations/94.sql:1364 or-chain-collapses-to-in`
- `grokability/snipe-it app/Http/Controllers/SetupController.php:213 else-after-return`
- `cloudflare/moltworker src/auth/middleware.ts:72 else-after-return`
- `ComicSparks/pikapika rust_builder/cargokit/build_tool/lib/src/builder.dart:201 else-after-return`
- `usememos/memos server/api/attachment_service_storage.go:380 if-else-returns-boolean`
- `FuelLabs/sway sway-core/src/semantic_analysis/namespace/namespace.rs:921 else-after-return`
- `ytdl-org/youtube-dl youtube_dl/downloader/rtsp.py:45 else-after-return`
- `six2dez/reconftw modules/web.sh:1214 else-after-return`
- `BrentOzarULTD/SQL-Server-First-Responder-Kit sp_Blitz.sql:6210 having-without-aggregate`
- `PHP-CS-Fixer/PHP-CS-Fixer tests/Runner/RunnerTest.php:450 ternary-yields-boolean`
- `LING71671/Open-ClaudeCode package/cli.js:1970 trailing-bare-return`
- `Chevey339/kelivo lib/features/mcp/widgets/mcp_server_edit_sheet.dart:884 else-after-return`
- `miniflux/v2 internal/reader/filter/filter.go:112 if-else-returns-boolean`
- `omerbenamram/evtx src/mta.rs:415 redundant-closure`
- `superdesigndev/treg tests/test_review_answers.py:66 trailing-bare-return`

### Orphan files

Seed `450845187fcf2345`; 100 of 94169 Findings.

- `Sky24n/GreenTravel green_travel_a/lib/res/colors.dart unreferenced`
- `superdesigndev/treg src/treg/alembic/versions/0079_enterprise_sso.py unreferenced`
- `fwdai/rowel src-tauri/crates/cli/src/testing.rs unreferenced`
- `grokability/snipe-it resources/lang/ca-ES/admin/consumables/table.php unreferenced`
- `cloudflare/moltworker skills/cloudflare-browser/scripts/video.js unreferenced`
- `gogs/gogs internal/dbtest/dbtest.go test-only`
- `Chevey339/kelivo lib/desktop/setting/user_profile_pane.dart unreferenced`
- `Panniantong/Agent-Reach agent_reach/runtime/update_notice.py test-only`
- `FuelLabs/fuels-rs packages/fuels-macros/src/setup_program_test/parsing.rs test-only`
- `wallabag/wallabag src/Event/Subscriber/GenerateCustomCSSSubscriber.php unreferenced`
- `elie222/rakazo apps/mobile/lib/layout/fold-layout.ts test-only`
- `docker/compose internal/e2e/scenario.go unreferenced`
- `dart-lang/build built_types/built_collection/lib/src/internal/test_helpers.dart test-only`
- `tobymao/sqlglot sqlglot/lineage.py test-only`
- `linebender/druid druid-shell/src/backend/shared/timer.rs unreferenced`
- `monicahq/monica resources/views/app/settings/account/billing/index.blade.php unreferenced`
- `Egonex-AI/Understand-Anything understand-anything-plugin/packages/dashboard/src/utils/force-layout.ts test-only`
- `twpayne/go-geom internal/geomtest/geomtest.go test-only`
- `dart-lang/pub-dev pkg/pub_integration/lib/src/scenarios/like_package.dart unreferenced`
- `scofield7419/Video-of-Thought vot/data/__init__.py unreferenced`
- `spacejam/sled src/sync/queue.rs unreferenced`
- `Leantime/leantime app/Views/Templates/components/forms/chip/option.blade.php unreferenced`
- `open-slide/open-slide packages/core/src/vite/routes/watchers.ts test-only`
- `MHSanaei/3x-ui internal/testpg/isolate.go test-only`
- `cddqssc/Caption-Trans lib/services/audio/audio_extractor.dart unreferenced`
- `mem0ai/mem0 mem0/vector_stores/weaviate.py test-only`
- `image-rs/imageproc src/proptest_utils.rs unreferenced`
- `octobercms/october modules/cms/classes/LayoutCode.php unreferenced`
- `bpmn-io/bpmn-js lib/features/snapping/index.js test-only`
- `cloudnative-pg/cloudnative-pg tests/internal/asserts/secrets/secrets.go test-only`
- `Davies-K/Taskez lib/widgets/DarkBackground/darkSplitBackground.dart unreferenced`
- `ScottSloan/Bili23-Downloader src/gui/component/log_list/item_delegate.py test-only`
- `Morganamilo/paru src/base.rs unreferenced`
- `aimeos/aimeos-laravel views/catalog/detail.blade.php unreferenced`
- `pastelsky/bundlephobia languages/package-route.ts test-only`
- `netdata/netdata src/go/internal/promprofile/validation/chart_checks.go unreferenced`
- `avdept/JellyBoxPlayer lib/src/presentation/widgets/desktop_dialog.dart unreferenced`
- `poljar/weechat-matrix matrix/utf.py test-only`
- `farion1231/cc-switch src-tauri/src/proxy/tests_issue_7271.rs unreferenced`
- `solidtime-io/solidtime app/Http/Controllers/Web/Controller.php unreferenced`
- `zuiidea/antd-admin apps/docs/content/zh/templates/_meta.js unreferenced`
- `ethereum/go-ethereum internal/blocktest/test_hash.go test-only`
- `ubuntu/app-center packages/app_center/lib/apps/apps.dart test-only`
- `fastapi/fastapi docs_src/pydantic_v1_in_v2/tutorial001.py unreferenced`
- `zed-industries/zed crates/agent/src/tools/evals/fixtures/extract_handle_command_output/before.rs unreferenced`
- `Sylius/Sylius src/Sylius/Component/Core/Model/OrderItemUnitInterface.php test-only`
- `unicity-sphere/sphere src/pages/SkillDetailPage.tsx unreferenced`
- `google/pprof internal/proftest/proftest.go test-only`
- `YuanDevTeam/OneXray pigeon/message.dart unreferenced`
- `fal-ai/fal projects/fal/src/fal/toolkit/file/providers/s3.py test-only`
- `bottlerocket-os/bottlerocket packages/packages.rs unreferenced`
- `FTXInfotech/laravel-adminpanel app/Exceptions/Handler.php unreferenced`
- `DietrichGebert/ponytail hooks/band/board.ts test-only`
- `lib/pq internal/pqtest/ztest.go test-only`
- `sass/dart-sass lib/src/js/legacy/value/string.dart unreferenced`
- `pymc-devs/pymc pymc/gp/cov.py test-only`
- `superradcompany/microsandbox sdk/rust/lib/sandbox/control_pipe.rs unreferenced`
- `anonaddy/anonaddy app/Mail/MailboxHeader.php test-only`
- `nexu-io/codex-slides skills/codex-slides/scripts/probe.mjs unreferenced`
- `ollama/ollama internal/testutil/gguf/gguf.go test-only`
- `GitJournal/GitJournal lib/core/processors/text_visitor.dart test-only`
- `github/spec-kit extensions/github/scripts/python/resolve_tasks.py unreferenced`
- `vercel-labs/agent-browser cli/src/native/flow/memory.rs unreferenced`
- `koel/koel resources/lang/es/auth.php unreferenced`
- `evolus/pencil app/views/collections/ShowHiddenCollectionDialog.js unreferenced`
- `alibaba/open-code-review acp/internal/testutil/stub.go test-only`
- `Tencent/mxflutter lib/src/widgets/src/packages/flutter/src/material/pickers/date_picker_header.dart unreferenced`
- `odysseus-dev/odysseus src/tools/__init__.py test-only`
- `clojure-rs/ClojureRS src/protocols/ipersistent_list.rs unreferenced`
- `pterodactyl/panel app/Repositories/Eloquent/PermissionRepository.php unreferenced`
- `Fission-AI/OpenSpec src/commands/show.ts test-only`
- `failsafe-security/artex internal/englishguard/guard.go unreferenced`
- `gskinnerTeam/flutter-wonderous-app lib/_tools/artifact_download_helper.dart unreferenced`
- `angr/angr angr/procedures/posix/sleep.py unreferenced`
- `apollographql/router apollo-router/src/plugins/test/subgraph_ext.rs test-only`
- `WINBIGFOX/TimeScribe lang/he/region.php unreferenced`
- `webdriverio/webdriverio e2e/session/helpers.ts test-only`
- `multica-ai/multica server/internal/testutil/pi_cleanup_other.go test-only`
- `Canardoux/flutter_sound td/taudio_web.dart unreferenced`
- `666ghj/MiroFish backend/app/utils/__init__.py test-only`
- `LLukas22/Jellyswarrm crates/jellyswarrm-proxy/src/http_tests/pipeline/regressions/web_client/routes.rs unreferenced`
- `coollabsio/coolify resources/views/livewire/project/service/database-backups.blade.php unreferenced`
- `ChatGPTNextWeb/NextChat public/serviceWorkerRegister.js unreferenced`
- `smallstep/certificates test/integration/scep/internal/x509/verify.go test-only`
- `memex-lab/memex lib/agent/context/user_knowledge_context_service.dart test-only`
- `spyder-ide/spyder spyder/plugins/findinfiles/widgets/search_thread.py test-only`
- `openinterpreter/openinterpreter codex-rs/external-agent-migration/src/service_tests/general.rs test-only`
- `investbrainapp/investbrain resources/views/components/ui/confirmation-modal.blade.php unreferenced`
- `ntegrals/openbrowser packages/core/src/bridge/mcp-types.ts unreferenced`
- `gtsteffaniak/filebrowser backend/internal/testutil/ffmpeg.go test-only`
- `firebase/flutterfire packages/cloud_firestore/cloud_firestore_platform_interface/lib/src/method_channel/utils/maps.dart unreferenced`
- `gcovr/gcovr src/gcovr/formats/gcov/parser/text.py unreferenced`
- `alloy-rs/core crates/sol-macro/doctests/types.rs unreferenced`
- `firefly-iii/firefly-iii app/Transformers/WebhookTransformer.php unreferenced`
- `LING71671/Open-ClaudeCode src/hooks/notifs/useNpmDeprecationNotification.tsx unreferenced`
- `ThreeDotsLabs/watermill internal/publisher/retry.go test-only`
- `OpenStrap/edge lib/data/restore_classification.dart test-only`
- `falconry/falcon falcon/bench/dj/hello/__init__.py unreferenced`
- `storytold/effectcraft crates/psd/src/counters.rs test-only`
- `SolidInvoice/SolidInvoice src/SaasBundle/Onboarding/Step/FeedbackStep.php test-only`

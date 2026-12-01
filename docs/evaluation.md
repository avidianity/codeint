# codeint Evaluation

Result: PASS.
Corpus measured on 2026-11-29.
Binary: `codeint 0.9.0`.
Manifest: `eval/panels.json` (927 panel entries across 918 unique repositories).
CI corpus workflow `.github/workflows/corpus-eval.yml` validates the separate 40-repository `eval/corpus.json` manifest (5 per built-in Language plugin) and does not run `eval/panels.json`.

## Machine profile

- Operating system: macos on aarch64
- CPU: Apple M5
- Logical CPUs: 10
- Memory: 32.0 GiB
- Runs per repository: 1

## Reference range panels

Each Reference range is the 10th to 90th percentile (linear interpolation) of the Production Source set ratios across the panel.
The standard deviation is the population standard deviation.
Calibration provenance: measured on 2026-11-29 with `codeint 0.9.0` on `eval/panels.json` (Erosion v1, Cognitive complexity v1, Verbosity v2, Duplication v2, Import cycles v1).

### dart

100 repositories: 30 Small, 40 Medium, 30 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 1 | 0.263 | 0.255 | 0.189 | 0.039 | 0.495 | 0.000 | 0.824 |
| Cognitive complexity | 1 | 0.195 | 0.180 | 0.154 | 0.000 | 0.378 | 0.000 | 0.823 |
| Verbosity | 2 | 0.004 | 0.002 | 0.006 | 0.000 | 0.011 | 0.000 | 0.033 |
| Duplication | 2 | 0.130 | 0.102 | 0.107 | 0.027 | 0.257 | 0.000 | 0.570 |
| Import cycles | 1 | 0.291 | 0.264 | 0.207 | 0.061 | 0.600 | 0.000 | 0.964 |

### go

100 repositories: 30 Small, 40 Medium, 30 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 1 | 0.518 | 0.520 | 0.170 | 0.304 | 0.746 | 0.149 | 0.924 |
| Cognitive complexity | 1 | 0.473 | 0.462 | 0.136 | 0.306 | 0.671 | 0.142 | 0.826 |
| Verbosity | 2 | 0.002 | 0.001 | 0.005 | 0.000 | 0.004 | 0.000 | 0.030 |
| Duplication | 2 | 0.117 | 0.093 | 0.098 | 0.034 | 0.243 | 0.000 | 0.581 |
| Import cycles | 1 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |

### php

100 repositories: 30 Small, 40 Medium, 30 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 1 | 0.337 | 0.359 | 0.204 | 0.064 | 0.591 | 0.000 | 0.769 |
| Cognitive complexity | 1 | 0.291 | 0.309 | 0.187 | 0.044 | 0.542 | 0.000 | 0.707 |
| Verbosity | 2 | 0.002 | 0.000 | 0.003 | 0.000 | 0.004 | 0.000 | 0.024 |
| Duplication | 2 | 0.116 | 0.079 | 0.099 | 0.025 | 0.209 | 0.000 | 0.676 |
| Import cycles | 1 | 0.048 | 0.011 | 0.075 | 0.000 | 0.133 | 0.000 | 0.451 |

### python

100 repositories: 30 Small, 40 Medium, 30 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 1 | 0.497 | 0.523 | 0.184 | 0.239 | 0.717 | 0.000 | 0.918 |
| Cognitive complexity | 1 | 0.461 | 0.480 | 0.154 | 0.249 | 0.637 | 0.000 | 0.812 |
| Verbosity | 2 | 0.005 | 0.003 | 0.007 | 0.000 | 0.011 | 0.000 | 0.051 |
| Duplication | 2 | 0.101 | 0.061 | 0.125 | 0.011 | 0.220 | 0.000 | 0.739 |
| Import cycles | 1 | 0.134 | 0.053 | 0.183 | 0.000 | 0.446 | 0.000 | 0.739 |

### rust

100 repositories: 30 Small, 40 Medium, 30 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 1 | 0.506 | 0.539 | 0.178 | 0.245 | 0.704 | 0.000 | 0.815 |
| Cognitive complexity | 1 | 0.378 | 0.379 | 0.163 | 0.176 | 0.585 | 0.000 | 0.766 |
| Verbosity | 2 | 0.002 | 0.001 | 0.003 | 0.000 | 0.005 | 0.000 | 0.025 |
| Duplication | 2 | 0.195 | 0.138 | 0.185 | 0.047 | 0.377 | 0.000 | 0.920 |
| Import cycles | 1 | 0.260 | 0.221 | 0.234 | 0.000 | 0.611 | 0.000 | 0.943 |

### shell

100 repositories: 30 Small, 48 Medium, 22 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 1 | 0.677 | 0.768 | 0.237 | 0.364 | 0.930 | 0.002 | 0.993 |
| Cognitive complexity | 1 | 0.544 | 0.615 | 0.237 | 0.218 | 0.828 | 0.002 | 0.903 |
| Verbosity | 2 | 0.013 | 0.004 | 0.026 | 0.000 | 0.031 | 0.000 | 0.158 |
| Duplication | 2 | 0.194 | 0.058 | 0.272 | 0.003 | 0.713 | 0.000 | 0.940 |

### sql

77 repositories: 30 Small, 26 Medium, 21 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 1 | 0.365 | 0.264 | 0.360 | 0.000 | 0.918 | 0.000 | 0.999 |
| Cognitive complexity | 1 | 0.427 | 0.437 | 0.359 | 0.000 | 0.902 | 0.000 | 1.000 |
| Verbosity | 2 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0.002 |
| Duplication | 2 | 0.353 | 0.224 | 0.344 | 0.000 | 0.909 | 0.000 | 0.969 |

### typescript-javascript

100 repositories: 30 Small, 40 Medium, 30 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 1 | 0.450 | 0.452 | 0.186 | 0.187 | 0.671 | 0.000 | 0.954 |
| Cognitive complexity | 1 | 0.326 | 0.326 | 0.160 | 0.121 | 0.532 | 0.000 | 0.888 |
| Verbosity | 2 | 0.000 | 0.000 | 0.001 | 0.000 | 0.002 | 0.000 | 0.004 |
| Duplication | 2 | 0.130 | 0.075 | 0.173 | 0.018 | 0.252 | 0.000 | 0.845 |
| Import cycles | 1 | 0.059 | 0.003 | 0.105 | 0.000 | 0.182 | 0.000 | 0.462 |

### typescript-javascript (react Framework profile)

50 repositories: 15 Small, 20 Medium, 15 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 1 | 0.313 | 0.291 | 0.191 | 0.054 | 0.566 | 0.000 | 0.806 |
| Cognitive complexity | 1 | 0.221 | 0.219 | 0.149 | 0.038 | 0.399 | 0.000 | 0.667 |
| Verbosity | 2 | 0.000 | 0.000 | 0.001 | 0.000 | 0.001 | 0.000 | 0.004 |
| Duplication | 2 | 0.142 | 0.092 | 0.172 | 0.026 | 0.315 | 0.007 | 0.826 |
| Import cycles | 1 | 0.058 | 0.012 | 0.098 | 0.000 | 0.202 | 0.000 | 0.422 |

### typescript-javascript (vue2 Framework profile)

50 repositories: 15 Small, 29 Medium, 6 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 1 | 0.227 | 0.197 | 0.166 | 0.025 | 0.479 | 0.000 | 0.595 |
| Cognitive complexity | 1 | 0.199 | 0.192 | 0.140 | 0.033 | 0.406 | 0.000 | 0.511 |
| Verbosity | 2 | 0.001 | 0.001 | 0.001 | 0.000 | 0.003 | 0.000 | 0.005 |
| Duplication | 2 | 0.130 | 0.106 | 0.125 | 0.023 | 0.267 | 0.000 | 0.753 |
| Import cycles | 1 | 0.042 | 0.001 | 0.074 | 0.000 | 0.128 | 0.000 | 0.306 |

### typescript-javascript (vue3 Framework profile)

50 repositories: 15 Small, 20 Medium, 15 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 1 | 0.230 | 0.203 | 0.156 | 0.042 | 0.438 | 0.000 | 0.631 |
| Cognitive complexity | 1 | 0.146 | 0.120 | 0.105 | 0.022 | 0.297 | 0.000 | 0.392 |
| Verbosity | 2 | 0.001 | 0.001 | 0.001 | 0.000 | 0.002 | 0.000 | 0.004 |
| Duplication | 2 | 0.135 | 0.093 | 0.150 | 0.021 | 0.297 | 0.003 | 0.871 |
| Import cycles | 1 | 0.110 | 0.031 | 0.159 | 0.000 | 0.325 | 0.000 | 0.676 |

## Native-parser recall and precision

Each bar is 98% recall and 98% precision on functions, decision points, and static imports, with no unexpected unparsable files.
A file that the oracle parses and codeint did not measure counts as a miss on every function, decision point, and import in it.

| Language | Oracle | Functions recall | Functions precision | Decision points recall | Decision points precision | Static imports recall | Static imports precision | Oracle-unparsable files | Unexpected unparsable files | Unmeasured files | Result |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| dart | measured | 99.99% (969875/969939) | 99.99% (969875/969907) | 99.98% (732501/732643) | 99.98% (732501/732625) | 99.99% (276153/276160) | 100.00% (276153/276153) | 297 | 0 | 1 | PASS |
| go | measured | 99.98% (418129/418197) | 100.00% (418129/418129) | 99.98% (1311725/1311877) | 100.00% (1311725/1311725) | 99.98% (362279/362341) | 100.00% (362279/362279) | 5 | 0 | 11 | PASS |
| php | measured | 99.99% (681967/681986) | 100.00% (681967/681967) | 99.99% (646876/646911) | 99.99% (646876/646890) | 99.99% (463290/463298) | 100.00% (463290/463290) | 102 | 0 | 6 | PASS |
| python | measured | 99.98% (448532/448615) | 99.99% (448532/448533) | 99.89% (814551/815429) | 99.99% (814551/814570) | 99.98% (234737/234771) | 100.00% (234737/234737) | 33 | 0 | 12 | PASS |
| rust | no oracle | - | - | - | - | - | - | - | - | - | PASS |
| shell | no oracle | - | - | - | - | - | - | - | - | - | PASS |
| sql | no oracle | - | - | - | - | - | - | - | - | - | PASS |
| typescript-javascript | no oracle | - | - | - | - | - | - | - | - | - | PASS |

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
| morluto/rea | typescript-javascript | large | large | 878227 | 1.062 s | 1399.9 MiB | 827060 |
| keystonejs/keystone | typescript-javascript | large | large | 64285 | 0.153 s | 82.1 MiB | 420917 |
| sc-forks/solidity-coverage | typescript-javascript | small | small | 2366 | 0.019 s | 19.9 MiB | 125679 |
| aurora-opensource/streetscape.gl | typescript-javascript | medium | medium | 15481 | 0.037 s | 25.2 MiB | 414159 |
| gitkraken/vscode-gitlens | typescript-javascript | large | large | 455567 | 0.343 s | 442.5 MiB | 1327703 |
| affaan-m/ECC | typescript-javascript | large | large | 109036 | 0.357 s | 318.8 MiB | 305350 |
| deepseek-ai/deepseek-harness | typescript-javascript | large | large | 499150 | 2.223 s | 1384.9 MiB | 224527 |
| cloudflare/computer | typescript-javascript | large | large | 60576 | 0.077 s | 120.8 MiB | 790291 |
| swamp-club/swamp | typescript-javascript | large | large | 1672532 | 0.867 s | 1044.3 MiB | 1928157 |
| react/react | typescript-javascript | large | large | 137633 | 0.392 s | 297.3 MiB | 351244 |
| cloudflare/moltworker | typescript-javascript | small | small | 3988 | 0.012 s | 16.7 MiB | 343119 |
| haydenull/logseq-plugin-agenda | typescript-javascript | medium | medium | 16684 | 0.022 s | 23.7 MiB | 759061 |
| anomalyco/opencode | typescript-javascript | large | large | 866321 | 10.642 s | 1139.6 MiB | 81407 |
| guopenghui/obsidian-language-learner | typescript-javascript | small | small | 5513 | 0.012 s | 16.2 MiB | 460441 |
| vuejs/vue | typescript-javascript | medium | medium | 20865 | 0.031 s | 41.9 MiB | 667754 |
| open-slide/open-slide | typescript-javascript | large | large | 125745 | 0.075 s | 95.9 MiB | 1672403 |
| joBr99/nspanel-lovelace-ui | typescript-javascript | medium | medium | 40043 | 0.067 s | 97.7 MiB | 593549 |
| n8n-io/n8n | typescript-javascript | large | large | 2038940 | 4.031 s | 2855.5 MiB | 505834 |
| evolus/pencil | typescript-javascript | large | large | 73989 | 0.074 s | 88.8 MiB | 997245 |
| lobehub/lobe-vidol | typescript-javascript | large | large | 79736 | 0.065 s | 63.6 MiB | 1222355 |
| firecrawl/firecrawl | typescript-javascript | large | large | 76503 | 0.243 s | 132.0 MiB | 315422 |
| oblador/react-native-animatable | typescript-javascript | small | small | 2053 | 0.015 s | 12.8 MiB | 134214 |
| appandflow/react-native-ease | typescript-javascript | small | small | 5639 | 1.040 s | 178.7 MiB | 5422 |
| DietrichGebert/ponytail | typescript-javascript | small | small | 3160 | 0.025 s | 20.6 MiB | 127197 |
| PierreBeucher/cloudypad | typescript-javascript | medium | medium | 14291 | 0.033 s | 33.1 MiB | 429335 |
| modem-dev/hunk | typescript-javascript | large | large | 132887 | 0.125 s | 223.0 MiB | 1066533 |
| microsoft/vscode | typescript-javascript | large | large | 2346633 | 3.959 s | 3593.9 MiB | 592693 |
| usekaneo/kaneo | typescript-javascript | large | large | 252983 | 0.243 s | 240.2 MiB | 1042730 |
| blocktronics/moebius | typescript-javascript | medium | medium | 21458 | 0.026 s | 41.4 MiB | 833442 |
| elie222/rakazo | typescript-javascript | large | large | 497908 | 0.472 s | 763.7 MiB | 1054832 |
| clash-verge-rev/clash-verge-rev | typescript-javascript | medium | medium | 45752 | 0.061 s | 72.5 MiB | 747466 |
| DevExpress/testcafe | typescript-javascript | medium | medium | 41378 | 0.136 s | 175.5 MiB | 303638 |
| webdriverio/webdriverio | typescript-javascript | large | large | 105673 | 0.198 s | 199.7 MiB | 532997 |
| anthropics/claude-code | typescript-javascript | medium | medium | 25348 | 0.163 s | 55.4 MiB | 155786 |
| mattdelacdev/WOW | typescript-javascript | small | small | 7609 | 0.014 s | 18.6 MiB | 550245 |
| PicGo/PicGo-Core | typescript-javascript | medium | medium | 12133 | 0.016 s | 27.3 MiB | 765676 |
| hiteshchoudhary/apihub | typescript-javascript | medium | medium | 23655 | 0.026 s | 25.2 MiB | 897049 |
| swimlane/ngx-graph | typescript-javascript | small | small | 7429 | 0.012 s | 19.6 MiB | 596933 |
| iptv-org/iptv | typescript-javascript | small | small | 3762 | 0.012 s | 17.0 MiB | 324116 |
| kody-hq/kody | typescript-javascript | large | large | 862054 | 0.884 s | 680.9 MiB | 975347 |
| vercel/next.js | typescript-javascript | large | large | 1148860 | 22.303 s | 1901.0 MiB | 51511 |
| sghall/resonance | typescript-javascript | small | small | 4507 | 0.009 s | 16.3 MiB | 493706 |
| jae-jae/Camtd | typescript-javascript | medium | medium | 17893 | 0.519 s | 217.9 MiB | 34508 |
| garrytan/gstack | typescript-javascript | large | large | 150277 | 0.363 s | 664.5 MiB | 414006 |
| stablyai/orca | typescript-javascript | large | large | 3455327 | 4.302 s | 2439.6 MiB | 803261 |
| reactjs/zh-hans.react.dev | typescript-javascript | medium | medium | 46030 | 0.059 s | 48.3 MiB | 777254 |
| excalidraw/excalidraw | typescript-javascript | large | large | 129323 | 0.079 s | 95.4 MiB | 1632150 |
| anvaka/city-roads | typescript-javascript | small | small | 2711 | 0.007 s | 13.9 MiB | 374191 |
| LING71671/Open-ClaudeCode | typescript-javascript | large | large | 420498 | 6.460 s | 707.1 MiB | 65095 |
| shadcn-ui/ui | typescript-javascript | large | large | 415871 | 0.475 s | 415.0 MiB | 876027 |
| Denrox/nestjs-microservices-example | typescript-javascript | small | small | 2308 | 0.013 s | 14.5 MiB | 172823 |
| earendil-works/pi | typescript-javascript | large | large | 338013 | 0.522 s | 568.1 MiB | 647986 |
| nodejs/node | typescript-javascript | large | large | 354321 | 2.567 s | 1395.4 MiB | 138048 |
| purifycss/purifycss | typescript-javascript | small | small | 2022 | 0.011 s | 14.5 MiB | 181101 |
| seo-skills/seo-audit-skill | typescript-javascript | large | large | 59183 | 0.043 s | 53.2 MiB | 1386277 |
| TauricResearch/TradingAgents | typescript-javascript | medium | medium | 27453 | 0.034 s | 45.9 MiB | 799144 |
| a-ghorbani/pocketpal-ai | typescript-javascript | large | large | 100676 | 0.124 s | 164.6 MiB | 811299 |
| Leonxlnx/taste-skill | typescript-javascript | medium | medium | 37977 | 0.057 s | 87.0 MiB | 668606 |
| ChrisAbdo/MotionVariants | typescript-javascript | small | small | 4167 | 0.009 s | 14.4 MiB | 456045 |
| addyosmani/agent-skills | typescript-javascript | small | small | 5321 | 0.013 s | 21.1 MiB | 403885 |
| codebymitch/TitanBot | typescript-javascript | medium | medium | 44312 | 0.039 s | 39.0 MiB | 1134934 |
| DataV-Team/DataV-React | typescript-javascript | small | small | 4511 | 0.011 s | 15.5 MiB | 406459 |
| yang991178/fluent-reader | typescript-javascript | medium | medium | 16354 | 0.808 s | 54.7 MiB | 20247 |
| mulaRahul/keyviz | typescript-javascript | small | small | 8592 | 0.021 s | 27.6 MiB | 400671 |
| shahabyazdi/react-multi-date-picker | typescript-javascript | medium | medium | 17903 | 0.014 s | 22.6 MiB | 1238344 |
| Netflix-Skunkworks/sketchy | typescript-javascript | small | small | 2703 | 0.011 s | 15.3 MiB | 247418 |
| star-history/star-history | typescript-javascript | small | small | 7060 | 0.013 s | 18.2 MiB | 557238 |
| bevacqua/react-dragula | typescript-javascript | medium | medium | 11927 | 0.021 s | 24.5 MiB | 575795 |
| axios/axios | typescript-javascript | small | small | 8576 | 0.029 s | 40.0 MiB | 295242 |
| sindresorhus/ora | typescript-javascript | small | small | 4447 | 0.015 s | 15.5 MiB | 287971 |
| modelcontextprotocol/modelcontextprotocol | typescript-javascript | small | small | 6393 | 0.024 s | 20.8 MiB | 269647 |
| jenissimo/unfake.js | typescript-javascript | small | small | 4207 | 0.022 s | 33.8 MiB | 190315 |
| zuiidea/antd-admin | typescript-javascript | medium | medium | 10417 | 0.020 s | 26.0 MiB | 522734 |
| dreamhunter2333/chatgpt-tarot-divination | typescript-javascript | small | small | 2989 | 0.009 s | 16.3 MiB | 336760 |
| GoogleCloudPlatform/knowledge-catalog | typescript-javascript | medium | medium | 36146 | 0.061 s | 100.5 MiB | 592625 |
| runtipi/runtipi | typescript-javascript | medium | medium | 25843 | 0.060 s | 53.2 MiB | 431968 |
| OpenCut-app/OpenCut | typescript-javascript | small | small | 6539 | 0.013 s | 19.9 MiB | 506420 |
| bpmn-io/bpmn-js | typescript-javascript | medium | medium | 17481 | 0.040 s | 63.4 MiB | 433620 |
| Raathigesh/fabulous | typescript-javascript | small | small | 3136 | 0.010 s | 15.1 MiB | 303042 |
| sinonjs/sinon | typescript-javascript | small | small | 4942 | 0.023 s | 35.7 MiB | 218954 |
| tailwindlabs/tailwindcss | typescript-javascript | medium | medium | 32288 | 0.096 s | 82.3 MiB | 337714 |
| githubdulong/Script | typescript-javascript | medium | medium | 17260 | 0.062 s | 54.5 MiB | 280278 |
| voidcosmos/npkill | typescript-javascript | small | small | 8582 | 0.021 s | 21.0 MiB | 406229 |
| puppeteer/puppeteer | typescript-javascript | medium | medium | 45921 | 0.071 s | 77.2 MiB | 646527 |
| louislam/uptime-kuma | typescript-javascript | medium | medium | 39388 | 0.054 s | 55.3 MiB | 727748 |
| microsoft/fast | typescript-javascript | medium | medium | 25172 | 0.136 s | 90.5 MiB | 184944 |
| nexu-io/codex-slides | typescript-javascript | medium | medium | 32212 | 0.020 s | 38.2 MiB | 1602936 |
| zulip/zulip-desktop | typescript-javascript | small | small | 6618 | 0.012 s | 17.6 MiB | 540405 |
| Egonex-AI/Understand-Anything | typescript-javascript | medium | medium | 33734 | 0.047 s | 66.6 MiB | 723915 |
| adamwdraper/Numeral-js | typescript-javascript | small | small | 4554 | 0.023 s | 20.4 MiB | 194251 |
| modelcontextprotocol/servers | typescript-javascript | medium | medium | 18539 | 0.053 s | 54.6 MiB | 352049 |
| margelo/react-native-vision-camera | typescript-javascript | medium | medium | 12773 | 0.031 s | 28.2 MiB | 407268 |
| ChatGPTNextWeb/NextChat | typescript-javascript | medium | medium | 37605 | 0.030 s | 44.4 MiB | 1253359 |
| taskforcesh/bullmq | typescript-javascript | medium | medium | 20633 | 0.172 s | 158.3 MiB | 119786 |
| pastelsky/bundlephobia | typescript-javascript | medium | medium | 30877 | 0.041 s | 37.5 MiB | 752001 |
| unicity-sphere/sphere | typescript-javascript | medium | medium | 40348 | 0.066 s | 68.6 MiB | 610252 |
| ntegrals/openbrowser | typescript-javascript | medium | medium | 13870 | 0.014 s | 24.4 MiB | 1023708 |
| ruanyf/webpack-demos | typescript-javascript | medium | medium | 48622 | 0.116 s | 104.7 MiB | 420009 |
| Fission-AI/OpenSpec | typescript-javascript | medium | medium | 36481 | 0.087 s | 118.1 MiB | 419203 |
| Eugeny/tabby | typescript-javascript | medium | medium | 26691 | 0.039 s | 48.0 MiB | 685021 |
| ultraworkers/claw-code | rust | large | large | 66932 | 0.126 s | 134.2 MiB | 532429 |
| SeaQL/sea-orm | rust | large | large | 71106 | 0.253 s | 206.2 MiB | 280918 |
| farion1231/cc-switch | rust | large | large | 180756 | 1.208 s | 335.5 MiB | 149576 |
| chenxiaolong/avbroot | rust | medium | medium | 21705 | 0.047 s | 51.5 MiB | 457968 |
| openai/codex | rust | large | large | 923524 | 3.885 s | 1693.6 MiB | 237690 |
| pkgxdev/pkgx | rust | small | small | 2566 | 0.023 s | 17.0 MiB | 112908 |
| rustdesk/rustdesk | rust | large | large | 153705 | 0.205 s | 219.1 MiB | 751064 |
| funstory-ai/BabelDOC | rust | medium | medium | 40655 | 0.117 s | 123.7 MiB | 348529 |
| lanyeeee/copymanga-downloader | rust | small | small | 5410 | 0.018 s | 25.4 MiB | 302528 |
| ki-editor/ki-editor | rust | large | large | 57827 | 0.096 s | 106.8 MiB | 600883 |
| pbakaus/impeccable | rust | large | large | 174633 | 0.855 s | 717.2 MiB | 204337 |
| H-M-H/Weylus | rust | small | small | 5631 | 0.072 s | 26.9 MiB | 78521 |
| estuary/flow | rust | large | large | 218496 | 0.871 s | 845.2 MiB | 250857 |
| tauri-apps/tauri | rust | large | large | 72342 | 0.198 s | 130.3 MiB | 366147 |
| messense/jieba-rs | rust | small | small | 2721 | 0.019 s | 21.9 MiB | 140778 |
| jely2002/youtube-dl-gui | rust | small | small | 8544 | 0.030 s | 33.0 MiB | 284159 |
| matthiaskrgr/cargo-cache | rust | small | small | 6072 | 0.019 s | 25.7 MiB | 317257 |
| lune-org/lune | rust | medium | medium | 16834 | 0.036 s | 39.5 MiB | 472548 |
| FyroxEngine/Fyrox | rust | large | large | 208676 | 0.284 s | 267.6 MiB | 735281 |
| zed-industries/zed | rust | large | large | 990700 | 3.579 s | 1258.8 MiB | 276803 |
| bottlerocket-os/bottlerocket | rust | small | small | 9590 | 0.061 s | 32.8 MiB | 156275 |
| astral-sh/uv | rust | large | large | 202794 | 0.635 s | 439.6 MiB | 319393 |
| linebender/druid | rust | medium | medium | 39982 | 0.074 s | 79.1 MiB | 537299 |
| GaoSSR/best-claude-hud | rust | small | small | 8948 | 0.023 s | 29.3 MiB | 387862 |
| rtk-ai/rtk | rust | large | large | 85424 | 0.199 s | 169.9 MiB | 429330 |
| loco-rs/loco | rust | medium | medium | 28842 | 0.098 s | 79.5 MiB | 293424 |
| unionlabs/union | rust | large | large | 181032 | 2.606 s | 1287.2 MiB | 69475 |
| bbqsrc/cargo-ndk | rust | small | small | 2131 | 0.020 s | 16.9 MiB | 108786 |
| dani-garcia/vaultwarden | rust | medium | medium | 31443 | 0.063 s | 77.4 MiB | 500100 |
| skymanbp/autoshade | rust | large | large | 101641 | 0.382 s | 296.7 MiB | 266048 |
| BurntSushi/ripgrep | rust | medium | medium | 25014 | 0.081 s | 73.2 MiB | 310431 |
| humblepenguinn/envio | rust | small | small | 5089 | 0.019 s | 21.1 MiB | 271127 |
| ccfddl/ccf-deadlines | rust | small | small | 8344 | 0.033 s | 37.2 MiB | 252109 |
| image-rs/imageproc | rust | small | small | 9145 | 0.051 s | 39.3 MiB | 178523 |
| openinterpreter/openinterpreter | rust | large | large | 752904 | 2.890 s | 1315.4 MiB | 260498 |
| qarmin/szyszka | rust | small | small | 3070 | 0.039 s | 20.5 MiB | 78474 |
| alacritty/alacritty | rust | medium | medium | 20755 | 0.060 s | 51.2 MiB | 347212 |
| paradedb/paradedb | rust | large | large | 155080 | 0.910 s | 275.8 MiB | 170410 |
| winnow-rs/winnow | rust | medium | medium | 11538 | 0.078 s | 60.2 MiB | 147863 |
| jpochyla/psst | rust | medium | medium | 19116 | 0.048 s | 40.9 MiB | 400329 |
| k06a/macpow | rust | small | small | 7311 | 0.083 s | 30.5 MiB | 87601 |
| databendlabs/databend | rust | large | large | 673349 | 1.955 s | 881.8 MiB | 344488 |
| apollographql/router | rust | large | large | 228867 | 0.665 s | 371.8 MiB | 343996 |
| tw93/Pake | rust | small | small | 9868 | 0.057 s | 46.0 MiB | 173201 |
| 1Password/arboard | rust | small | small | 2592 | 0.015 s | 19.5 MiB | 171857 |
| sharkdp/bat | rust | small | small | 8634 | 0.104 s | 56.1 MiB | 82830 |
| omerbenamram/evtx | rust | medium | medium | 16971 | 0.052 s | 64.2 MiB | 326365 |
| FuelLabs/sway | rust | large | large | 177626 | 0.329 s | 233.7 MiB | 540527 |
| actix/actix | rust | small | small | 5523 | 0.028 s | 26.7 MiB | 193854 |
| torrentplayer/torrentplayer | rust | medium | medium | 37094 | 0.098 s | 92.8 MiB | 380383 |
| starship/starship | rust | medium | medium | 20476 | 0.069 s | 52.6 MiB | 296663 |
| storytold/effectcraft | rust | large | large | 296619 | 1.382 s | 743.2 MiB | 214662 |
| superradcompany/microsandbox | rust | large | large | 302529 | 0.805 s | 482.2 MiB | 375769 |
| wasm-bindgen/wasm-bindgen | rust | large | large | 295349 | 0.834 s | 589.1 MiB | 354167 |
| LLukas22/Jellyswarrm | rust | medium | medium | 44746 | 0.081 s | 80.2 MiB | 549323 |
| typst/typst | rust | large | large | 95614 | 0.175 s | 165.6 MiB | 545889 |
| kata-containers/kata-containers | rust | large | large | 139677 | 0.475 s | 280.8 MiB | 294114 |
| EpicGames/lore | rust | large | large | 331667 | 1.265 s | 948.0 MiB | 262273 |
| crocuda/pipelight | rust | small | small | 6469 | 0.033 s | 24.8 MiB | 193509 |
| FuelLabs/fuel-core | rust | large | large | 98333 | 0.199 s | 145.6 MiB | 494929 |
| spacejam/sled | rust | small | small | 6000 | 0.020 s | 33.2 MiB | 304939 |
| bytestring-net/bevy_lunex | rust | small | small | 4635 | 0.092 s | 33.1 MiB | 50559 |
| Morganamilo/paru | rust | medium | medium | 10753 | 0.094 s | 38.4 MiB | 114582 |
| yuxino/Mimi | rust | large | large | 77176 | 0.288 s | 215.6 MiB | 268017 |
| vercel-labs/agent-browser | rust | large | large | 93180 | 1.432 s | 276.3 MiB | 65057 |
| pydantic/monty | rust | large | large | 142931 | 0.345 s | 346.0 MiB | 414183 |
| mfontanini/presenterm | rust | medium | medium | 16815 | 0.034 s | 42.3 MiB | 496145 |
| j178/prek | rust | medium | medium | 34936 | 0.137 s | 80.6 MiB | 255939 |
| rust-num/num-traits | rust | small | small | 3784 | 0.023 s | 27.2 MiB | 161543 |
| clojure-rs/ClojureRS | rust | small | small | 4995 | 0.017 s | 23.5 MiB | 298072 |
| vi/websocat | rust | small | small | 9867 | 0.026 s | 28.6 MiB | 386237 |
| sharkdp/fd | rust | small | small | 3373 | 0.024 s | 23.1 MiB | 138453 |
| crossbeam-rs/crossbeam | rust | medium | medium | 13785 | 0.057 s | 68.0 MiB | 242168 |
| tower-rs/tower-http | rust | medium | medium | 13371 | 0.036 s | 44.0 MiB | 371488 |
| RustCrypto/AEADs | rust | small | small | 4486 | 0.030 s | 40.8 MiB | 149574 |
| Leafwing-Studios/leafwing-input-manager | rust | small | small | 7882 | 0.031 s | 40.9 MiB | 254064 |
| FuelLabs/fuels-rs | rust | medium | medium | 16058 | 0.169 s | 57.2 MiB | 94845 |
| Nazariglez/notan | rust | medium | medium | 18640 | 0.134 s | 44.6 MiB | 138676 |
| unicity-aos/aos-ce | rust | medium | medium | 37509 | 0.076 s | 79.1 MiB | 490373 |
| anza-xyz/pinocchio | rust | medium | medium | 17271 | 0.104 s | 57.9 MiB | 165444 |
| pop-os/libcosmic | rust | medium | medium | 45933 | 0.072 s | 68.8 MiB | 642290 |
| neon-bindings/neon | rust | medium | medium | 13868 | 0.038 s | 45.7 MiB | 366527 |
| RoaringBitmap/roaring-rs | rust | small | small | 8686 | 0.033 s | 39.0 MiB | 265173 |
| Ruddle/Fomos | rust | small | small | 6856 | 0.023 s | 22.5 MiB | 300009 |
| fwdai/rowel | rust | medium | medium | 45674 | 0.181 s | 136.4 MiB | 252144 |
| cjpais/Handy | rust | medium | medium | 23081 | 0.059 s | 63.1 MiB | 390620 |
| cross-rs/cross | rust | medium | medium | 11551 | 0.037 s | 37.3 MiB | 316193 |
| pls-rs/pls | rust | small | small | 3981 | 0.018 s | 23.2 MiB | 226404 |
| AlexsJones/llmfit | rust | medium | medium | 37486 | 0.110 s | 104.1 MiB | 339661 |
| zerobrewhq/zerobrew | rust | medium | medium | 14252 | 0.040 s | 43.9 MiB | 358808 |
| paperclip-rs/paperclip | rust | medium | medium | 13889 | 0.032 s | 41.8 MiB | 438598 |
| ck-zhang/reddix | rust | medium | medium | 16789 | 0.051 s | 47.8 MiB | 330530 |
| fujiapple852/trippy | rust | medium | medium | 17119 | 0.118 s | 53.3 MiB | 144700 |
| alloy-rs/core | rust | medium | medium | 32530 | 0.129 s | 78.1 MiB | 252971 |
| napi-rs/napi-rs | rust | medium | medium | 48962 | 1.269 s | 259.6 MiB | 38575 |
| jeremychone/rust-genai | rust | medium | medium | 18076 | 0.086 s | 51.7 MiB | 210927 |
| tokio-rs/axum | rust | medium | medium | 16103 | 0.087 s | 61.7 MiB | 184994 |
| rust-lang/rustup | rust | medium | medium | 15159 | 0.081 s | 65.0 MiB | 186934 |
| actix/actix-web | rust | medium | medium | 36952 | 0.127 s | 88.0 MiB | 290016 |
| tokio-rs/tracing | rust | medium | medium | 23328 | 0.134 s | 84.2 MiB | 173996 |
| coollabsio/coolify | php | large | large | 227555 | 11.733 s | 610.6 MiB | 19395 |
| kanboard/kanboard | php | large | large | 117429 | 1.193 s | 186.1 MiB | 98441 |
| bobthecow/psysh | php | medium | medium | 36911 | 0.047 s | 59.4 MiB | 787975 |
| laravel/framework | php | large | large | 132960 | 0.573 s | 300.2 MiB | 232083 |
| googleapis/google-api-php-client | php | small | small | 3169 | 0.010 s | 15.0 MiB | 307003 |
| symfony/console | php | medium | medium | 17886 | 0.041 s | 42.7 MiB | 431724 |
| nuxsmin/sysPass | php | large | large | 61038 | 0.464 s | 176.2 MiB | 131547 |
| symfony/symfony | php | large | large | 1030120 | 1.465 s | 1138.4 MiB | 703343 |
| doctrine/dbal | php | medium | medium | 31726 | 0.054 s | 38.3 MiB | 583774 |
| composer/composer | php | large | large | 50034 | 0.053 s | 52.7 MiB | 948013 |
| pterodactyl/panel | php | medium | medium | 26410 | 0.822 s | 178.3 MiB | 32113 |
| SolidInvoice/SolidInvoice | php | large | large | 68748 | 0.159 s | 111.0 MiB | 432917 |
| monicahq/monica | php | large | large | 171658 | 0.688 s | 279.1 MiB | 249543 |
| firefly-iii/firefly-iii | php | large | large | 109763 | 0.645 s | 158.7 MiB | 170264 |
| krayin/laravel-crm | php | large | large | 59939 | 1.302 s | 201.2 MiB | 46043 |
| dingo/api | php | small | small | 4250 | 0.012 s | 15.8 MiB | 343851 |
| livewire/livewire | php | medium | medium | 21413 | 0.079 s | 58.8 MiB | 271539 |
| RSS-Bridge/rss-bridge | php | large | large | 74110 | 0.031 s | 54.1 MiB | 2419336 |
| guzzle/guzzle | php | medium | medium | 12931 | 0.062 s | 54.5 MiB | 209766 |
| phpDocumentor/ReflectionDocBlock | php | small | small | 3222 | 0.014 s | 15.5 MiB | 225515 |
| PHPMailer/PHPMailer | php | small | small | 5717 | 0.016 s | 18.3 MiB | 366993 |
| PrestaShop/PrestaShop | php | large | large | 385016 | 2.917 s | 852.2 MiB | 131994 |
| DesignPatternsPHP/DesignPatternsPHP | php | small | small | 2018 | 0.098 s | 12.5 MiB | 20584 |
| matomo-org/matomo | php | large | large | 273264 | 2.782 s | 690.2 MiB | 98233 |
| solidtime-io/solidtime | php | medium | medium | 25908 | 4.653 s | 148.9 MiB | 5568 |
| phpDocumentor/TypeResolver | php | small | small | 2654 | 0.218 s | 51.5 MiB | 12166 |
| TasmoAdmin/TasmoAdmin | php | small | small | 6382 | 0.079 s | 23.6 MiB | 80575 |
| Seldaek/monolog | php | small | small | 8691 | 0.060 s | 20.5 MiB | 145254 |
| sebastianbergmann/phpunit | php | large | large | 85993 | 0.491 s | 121.7 MiB | 175075 |
| fruitcake/laravel-debugbar | php | small | small | 5231 | 0.035 s | 18.7 MiB | 151450 |
| sebastianbergmann/php-code-coverage | php | medium | medium | 16042 | 0.072 s | 46.9 MiB | 221550 |
| ellite/Wallos | php | medium | medium | 46835 | 1.571 s | 75.9 MiB | 29817 |
| FTXInfotech/laravel-adminpanel | php | medium | medium | 12612 | 0.478 s | 364.5 MiB | 26395 |
| bcit-ci/CodeIgniter | php | medium | medium | 28489 | 0.033 s | 34.8 MiB | 854510 |
| nikic/PHP-Parser | php | medium | medium | 17251 | 0.054 s | 47.1 MiB | 318284 |
| owncloud/core | php | large | large | 116050 | 0.418 s | 241.0 MiB | 277787 |
| commerceguys/addressing | php | small | small | 5217 | 0.013 s | 15.9 MiB | 389073 |
| koel/koel | php | medium | medium | 41428 | 0.140 s | 104.7 MiB | 294914 |
| cakephp/cakephp | php | large | large | 77300 | 0.143 s | 171.4 MiB | 539860 |
| aimeos/aimeos-laravel | php | small | small | 2500 | 0.011 s | 13.8 MiB | 235774 |
| briannesbitt/Carbon | php | medium | medium | 30625 | 0.113 s | 91.8 MiB | 270766 |
| symfony/http-foundation | php | small | small | 9108 | 0.022 s | 23.9 MiB | 408789 |
| Sylius/Sylius | php | large | large | 172192 | 0.998 s | 228.9 MiB | 172547 |
| getgrav/grav | php | large | large | 70378 | 0.185 s | 85.2 MiB | 379799 |
| swlib/saber | php | small | small | 2334 | 0.012 s | 12.3 MiB | 191018 |
| phpspec/prophecy | php | small | small | 9821 | 0.020 s | 16.3 MiB | 492286 |
| grokability/snipe-it | php | large | large | 583444 | 10.139 s | 665.1 MiB | 57546 |
| barryvdh/laravel-ide-helper | php | small | small | 3677 | 0.021 s | 16.6 MiB | 174642 |
| crater-invoice-inc/crater | php | medium | medium | 29109 | 27.486 s | 567.0 MiB | 1059 |
| osgochina/swoole-crontab | php | small | small | 4970 | 2.077 s | 298.2 MiB | 2393 |
| opencart/opencart | php | large | large | 92137 | 28.052 s | 1447.2 MiB | 3285 |
| zdhxiong/mdclub | php | medium | medium | 11555 | 0.053 s | 22.3 MiB | 218307 |
| Intervention/image | php | medium | medium | 17000 | 0.139 s | 51.1 MiB | 122069 |
| symfony/http-kernel | php | medium | medium | 11930 | 0.102 s | 32.5 MiB | 116967 |
| Las-Fuerzas-Del-Cielo/Sistema-Anti-Fraude-Electoral | php | large | large | 102997 | 0.097 s | 63.5 MiB | 1065099 |
| phpstan/phpstan | php | small | small | 2563 | 0.036 s | 23.6 MiB | 72038 |
| fightbulc/moment.php | php | small | small | 3033 | 0.016 s | 13.7 MiB | 183972 |
| digininja/DVWA | php | small | small | 8614 | 0.063 s | 19.6 MiB | 135990 |
| tedious/Stash | php | small | small | 2406 | 0.045 s | 13.7 MiB | 53460 |
| PHPOffice/PhpSpreadsheet | php | large | large | 106653 | 1.007 s | 178.2 MiB | 105906 |
| phpmyadmin/phpmyadmin | php | large | large | 96506 | 0.337 s | 129.6 MiB | 286654 |
| pdepend/pdepend | php | medium | medium | 19580 | 0.390 s | 70.1 MiB | 50253 |
| vrana/adminer | php | medium | medium | 38034 | 0.097 s | 44.8 MiB | 393210 |
| thephpleague/flysystem | php | medium | medium | 10123 | 0.089 s | 21.7 MiB | 113786 |
| PHP-CS-Fixer/PHP-CS-Fixer | php | large | large | 63682 | 0.491 s | 214.7 MiB | 129663 |
| web-token/jwt-framework | php | medium | medium | 28687 | 0.167 s | 55.4 MiB | 171562 |
| filp/whoops | php | small | small | 2157 | 0.026 s | 17.0 MiB | 82198 |
| symfony/polyfill-mbstring | php | small | small | 4626 | 0.017 s | 12.8 MiB | 278175 |
| CodepadME/laravel-tricks | php | small | small | 3615 | 0.122 s | 32.9 MiB | 29596 |
| wallabag/wallabag | php | medium | medium | 20514 | 0.070 s | 56.3 MiB | 294972 |
| predis/predis | php | medium | medium | 22594 | 0.092 s | 76.5 MiB | 245170 |
| mlazarov/supervisord-monitor | php | medium | medium | 24568 | 0.112 s | 33.2 MiB | 219347 |
| spatie/laravel-permission | php | small | small | 2608 | 0.080 s | 23.4 MiB | 32490 |
| pgrimaud/instagram-user-feed | php | small | small | 6126 | 0.013 s | 16.1 MiB | 456219 |
| HaschekSolutions/pictshare | php | small | small | 4669 | 0.201 s | 34.8 MiB | 23218 |
| SpartnerNL/Laravel-Excel | php | small | small | 7326 | 0.094 s | 21.0 MiB | 77744 |
| phparkitect/arkitect | php | small | small | 4848 | 0.049 s | 19.0 MiB | 99923 |
| ramsey/uuid | php | small | small | 4424 | 0.102 s | 22.3 MiB | 43490 |
| typecho/typecho | php | medium | medium | 23232 | 0.157 s | 54.0 MiB | 148333 |
| atymic/twitter | php | small | small | 2533 | 0.040 s | 12.9 MiB | 62768 |
| aureuserp/aureuserp | php | large | large | 429338 | 4.643 s | 543.4 MiB | 92466 |
| phacility/phabricator | php | large | large | 482175 | 0.732 s | 330.1 MiB | 658303 |
| PHPOffice/PHPWord | php | medium | medium | 27074 | 0.102 s | 46.2 MiB | 265299 |
| AdvancedCustomFields/acf | php | medium | medium | 35689 | 0.196 s | 126.2 MiB | 181963 |
| Leantime/leantime | php | large | large | 79468 | 0.349 s | 177.7 MiB | 227889 |
| pestphp/pest | php | medium | medium | 21066 | 0.045 s | 38.3 MiB | 463757 |
| WINBIGFOX/TimeScribe | php | medium | medium | 15695 | 0.031 s | 27.9 MiB | 505350 |
| investbrainapp/investbrain | php | medium | medium | 11589 | 1.506 s | 163.5 MiB | 7698 |
| dompdf/dompdf | php | medium | medium | 22191 | 0.032 s | 25.5 MiB | 689476 |
| octobercms/october | php | large | large | 119795 | 17.759 s | 851.0 MiB | 6746 |
| roundcube/roundcubemail | php | large | large | 63416 | 0.411 s | 98.5 MiB | 154383 |
| libretime/libretime | php | large | large | 90706 | 5.134 s | 206.9 MiB | 17666 |
| z-song/laravel-admin | php | medium | medium | 23640 | 0.175 s | 63.0 MiB | 134928 |
| laramint/laravel-brain | php | medium | medium | 23558 | 0.863 s | 215.2 MiB | 27283 |
| nextcloud/all-in-one | php | medium | medium | 12857 | 0.027 s | 22.5 MiB | 481767 |
| open-telemetry/opentelemetry-php | php | medium | medium | 27889 | 0.139 s | 59.8 MiB | 201290 |
| anonaddy/anonaddy | php | medium | medium | 36453 | 0.055 s | 42.9 MiB | 662880 |
| vanilophp/framework | php | medium | medium | 20014 | 0.062 s | 38.8 MiB | 321915 |
| Codeception/Codeception | php | medium | medium | 15208 | 0.037 s | 28.6 MiB | 406955 |
| webonyx/graphql-php | php | medium | medium | 21389 | 0.038 s | 39.3 MiB | 560582 |
| flutter/flutter | dart | large | large | 807242 | 2.265 s | 1253.8 MiB | 356452 |
| firebase/flutterfire | dart | large | large | 64761 | 0.230 s | 117.2 MiB | 281168 |
| AppFlowy-IO/AppFlowy | dart | large | large | 229243 | 0.389 s | 228.9 MiB | 589194 |
| ABausG/home_widget | dart | medium | medium | 31117 | 0.091 s | 49.2 MiB | 340992 |
| chen08209/FlClash | dart | large | large | 135119 | 0.376 s | 229.2 MiB | 359716 |
| lollipopkit/flutter_server_box | dart | large | large | 246268 | 1.472 s | 613.7 MiB | 167341 |
| namanshergill/diohub | dart | large | large | 57772 | 0.114 s | 51.1 MiB | 508410 |
| brianegan/flutter_architecture_samples | dart | medium | medium | 12616 | 0.075 s | 27.3 MiB | 167116 |
| Predidit/Kazumi | dart | large | large | 65967 | 0.042 s | 39.6 MiB | 1574996 |
| simplezhli/flutter_deer | dart | medium | medium | 16839 | 0.019 s | 20.2 MiB | 882495 |
| Davies-K/Taskez | dart | small | small | 8239 | 0.012 s | 15.5 MiB | 691235 |
| Sle2p/AniCh | dart | medium | medium | 27488 | 0.032 s | 36.0 MiB | 862648 |
| OpenStrap/edge | dart | large | large | 153065 | 0.219 s | 247.6 MiB | 699525 |
| ComicSparks/pikapika | dart | medium | medium | 31946 | 0.078 s | 44.0 MiB | 409844 |
| alibaba/flutter-go | dart | medium | medium | 26521 | 0.036 s | 28.9 MiB | 737364 |
| nightmare-space/any_share | dart | small | small | 9122 | 0.022 s | 18.3 MiB | 416133 |
| ImranR98/Obtainium | dart | medium | medium | 33892 | 0.030 s | 39.5 MiB | 1128807 |
| alibaba/fish-redux | dart | small | small | 4484 | 0.020 s | 19.5 MiB | 229644 |
| yako-dev/flutter-settings-ui | dart | medium | medium | 16908 | 0.025 s | 23.8 MiB | 671422 |
| getlantern/lantern | dart | medium | medium | 46251 | 0.111 s | 70.2 MiB | 415146 |
| sunarya-thito/shadcn_flutter | dart | large | large | 132538 | 0.128 s | 107.1 MiB | 1034248 |
| xiaoyaocz/dart_simple_live | dart | medium | medium | 39907 | 0.080 s | 37.0 MiB | 500181 |
| UnboundTechCo/defyxVPN | dart | medium | medium | 21628 | 0.031 s | 27.9 MiB | 692636 |
| bagisto/opensource-ecommerce-mobile-app | dart | large | large | 71308 | 0.051 s | 49.4 MiB | 1388433 |
| dart-lang/pub-dev | dart | large | large | 66434 | 0.150 s | 110.5 MiB | 441729 |
| CarGuo/gsy_github_app_flutter | dart | medium | medium | 36339 | 0.043 s | 42.1 MiB | 851679 |
| wanghongenpin/proxypin | dart | large | large | 67319 | 0.056 s | 70.5 MiB | 1211475 |
| 2d-inc/HistoryOfEverything | dart | small | small | 4833 | 0.011 s | 14.7 MiB | 429699 |
| Notsfsssf/pixez-flutter | dart | large | large | 62354 | 0.177 s | 137.3 MiB | 352620 |
| cfug/dio | dart | small | small | 7698 | 0.022 s | 23.0 MiB | 353520 |
| samarthagarwal/FlutterScreens | dart | small | small | 3362 | 0.011 s | 13.2 MiB | 314674 |
| ubuntu/app-center | dart | medium | medium | 19309 | 0.032 s | 35.2 MiB | 602456 |
| felangel/bloc | dart | medium | medium | 11606 | 0.046 s | 41.8 MiB | 249948 |
| Canardoux/flutter_sound | dart | small | small | 6988 | 0.019 s | 29.4 MiB | 367324 |
| flutterchina/flukit | dart | small | small | 4586 | 0.015 s | 13.5 MiB | 312262 |
| jonataslaw/getx | dart | medium | medium | 15922 | 0.022 s | 24.8 MiB | 712667 |
| jiangtian616/JHenTai | dart | large | large | 56631 | 0.090 s | 62.1 MiB | 627735 |
| flame-engine/flame | dart | large | large | 102657 | 0.136 s | 126.5 MiB | 757437 |
| miru-project/miru-app | dart | medium | medium | 19261 | 0.050 s | 34.5 MiB | 386778 |
| KaringX/clashmi | dart | medium | medium | 35882 | 1.652 s | 201.9 MiB | 21724 |
| Sky24n/flutter_wanandroid | dart | small | small | 7314 | 0.013 s | 17.9 MiB | 559057 |
| StacDev/stac | dart | medium | medium | 46713 | 0.085 s | 69.6 MiB | 549463 |
| ComicSparks/jasmine | dart | medium | medium | 19537 | 0.022 s | 25.5 MiB | 899383 |
| mirarr-app/network-checker | dart | medium | medium | 47487 | 0.031 s | 38.3 MiB | 1544385 |
| btwld/fvm | dart | small | small | 9465 | 0.054 s | 30.4 MiB | 176706 |
| RivaanRanawat/instagram-flutter-clone | dart | small | small | 2253 | 0.009 s | 11.7 MiB | 264851 |
| liuchuancong/pure_live_TV | dart | large | large | 101277 | 0.222 s | 143.5 MiB | 455833 |
| 4seer/openflutterecommerceapp | dart | medium | medium | 14298 | 0.018 s | 19.7 MiB | 783502 |
| jesusrp98/spacex-go | dart | small | small | 6157 | 0.013 s | 15.9 MiB | 485528 |
| rrousselGit/provider | dart | small | small | 4209 | 0.026 s | 22.7 MiB | 161522 |
| appshubcc/Bettbox | dart | large | large | 116100 | 0.274 s | 265.0 MiB | 423753 |
| appditto/natrium_wallet_flutter | dart | medium | medium | 26770 | 0.031 s | 40.8 MiB | 853643 |
| Regncreative/PulseDiagnostics | dart | medium | medium | 41735 | 0.042 s | 44.3 MiB | 992118 |
| echo-loop/Echo-Loop | dart | large | large | 182413 | 0.389 s | 230.7 MiB | 468366 |
| pawlik92/flutter_whirlpool | dart | small | small | 2303 | 0.007 s | 12.0 MiB | 310311 |
| bepass-org/oblivion | dart | medium | medium | 12297 | 0.024 s | 32.9 MiB | 520116 |
| Tencent/mxflutter | dart | large | large | 86909 | 0.376 s | 83.3 MiB | 230961 |
| harmonoid/harmonoid | dart | medium | medium | 25140 | 0.039 s | 35.5 MiB | 649121 |
| ionicfirebaseapp/getwidget | dart | medium | medium | 11792 | 0.020 s | 24.7 MiB | 583628 |
| aaronoe/FlutterCinematic | dart | small | small | 2000 | 0.007 s | 11.8 MiB | 270599 |
| Chevey339/kelivo | dart | large | large | 660589 | 5.214 s | 735.9 MiB | 126703 |
| hacktons/convex_bottom_bar | dart | small | small | 2492 | 0.008 s | 12.4 MiB | 298644 |
| sdegenaar/liquid_glass_widgets | dart | large | large | 96131 | 0.093 s | 116.2 MiB | 1038666 |
| mhmzdev/the-holy-quran-app | dart | small | small | 4017 | 0.013 s | 16.2 MiB | 314739 |
| hamaluik/timecop | dart | small | small | 8733 | 0.014 s | 18.5 MiB | 625986 |
| gskinnerTeam/flutter-wonderous-app | dart | medium | medium | 23407 | 0.022 s | 28.5 MiB | 1079644 |
| bp74/StageXL | dart | medium | medium | 17524 | 0.021 s | 23.5 MiB | 850002 |
| gokadzev/Musify | dart | medium | medium | 39949 | 0.035 s | 41.1 MiB | 1157932 |
| mirarr-app/mirarr | dart | medium | medium | 28302 | 0.026 s | 31.7 MiB | 1080317 |
| guilherme-v/flutter-clean-architecture-example | dart | small | small | 3020 | 0.011 s | 13.9 MiB | 265557 |
| GitJournal/GitJournal | dart | medium | medium | 28316 | 0.041 s | 50.6 MiB | 698232 |
| YuanDevTeam/OneXray | dart | large | large | 67241 | 0.082 s | 102.2 MiB | 816064 |
| sass/dart-sass | dart | medium | medium | 40673 | 0.073 s | 73.5 MiB | 560050 |
| avdept/JellyBoxPlayer | dart | large | large | 86644 | 0.107 s | 109.0 MiB | 809266 |
| TheAlphamerc/flutter_twitter_clone | dart | medium | medium | 13582 | 0.021 s | 17.7 MiB | 644102 |
| ryanheise/audio_service | dart | small | small | 5891 | 0.017 s | 16.5 MiB | 349934 |
| bostrot/wslmanager | dart | large | large | 56761 | 0.062 s | 72.8 MiB | 917815 |
| xuelongqy/flutter_easy_refresh | dart | medium | medium | 17664 | 0.030 s | 29.2 MiB | 596051 |
| Sky24n/GreenTravel | dart | small | small | 2339 | 0.008 s | 12.6 MiB | 297905 |
| isar/isar | dart | medium | medium | 10399 | 0.049 s | 42.9 MiB | 213125 |
| dart-lang/build | dart | medium | medium | 40435 | 0.112 s | 97.8 MiB | 362236 |
| akaMrNagar/Mindful | dart | large | large | 50358 | 0.076 s | 52.3 MiB | 660873 |
| gskinnerTeam/flutter-folio | dart | medium | medium | 11083 | 0.022 s | 18.1 MiB | 499259 |
| tekartik/sembast.dart | dart | medium | medium | 11395 | 0.026 s | 30.2 MiB | 444180 |
| pichillilorenzo/flutter_inappwebview | dart | large | large | 109308 | 0.232 s | 135.0 MiB | 471197 |
| cddqssc/Caption-Trans | dart | small | small | 8250 | 0.012 s | 17.0 MiB | 701051 |
| HTWMedia/HTV | dart | small | small | 5686 | 0.012 s | 14.7 MiB | 478398 |
| roughike/inKino | dart | small | small | 5042 | 0.012 s | 15.4 MiB | 410348 |
| Tarikul711/flutter-ecommerce | dart | small | small | 2290 | 0.008 s | 12.3 MiB | 288930 |
| best-flutter/flutter_swiper | dart | small | small | 2653 | 0.008 s | 13.2 MiB | 315538 |
| Tkko/Flutter_Pinput | dart | small | small | 3634 | 0.023 s | 16.6 MiB | 157265 |
| GhostenEditor/Ghosten-Player | dart | medium | medium | 31040 | 0.031 s | 33.1 MiB | 1005746 |
| ReactiveX/rxdart | dart | small | small | 6582 | 0.026 s | 29.1 MiB | 251616 |
| kangpeiqin/bilivideo_down | dart | small | small | 2947 | 0.008 s | 12.3 MiB | 379243 |
| Hyper-Beast/BiliTV | dart | medium | medium | 17090 | 0.016 s | 20.1 MiB | 1061433 |
| GimelStudio/GimelStudio | dart | small | small | 8142 | 0.020 s | 16.5 MiB | 414685 |
| memex-lab/memex | dart | large | large | 132941 | 0.108 s | 130.1 MiB | 1226984 |
| simolus3/drift | dart | large | large | 93152 | 0.189 s | 143.3 MiB | 491746 |
| iebb/mithka | dart | large | large | 301912 | 0.180 s | 204.4 MiB | 1673806 |
| breeze-project-org/Breeze | dart | large | large | 84508 | 0.203 s | 156.2 MiB | 417258 |
| open-mmlab/mmsegmentation | python | large | large | 62867 | 0.062 s | 61.2 MiB | 1010810 |
| google-deepmind/sonnet | python | small | small | 9251 | 0.016 s | 23.8 MiB | 587804 |
| ruotianluo/self-critical.pytorch | python | small | small | 6130 | 0.099 s | 24.4 MiB | 61832 |
| huggingface/accelerate | python | medium | medium | 34480 | 0.027 s | 41.0 MiB | 1274961 |
| Ekultek/Zeus-Scanner | python | small | small | 5714 | 0.009 s | 15.2 MiB | 609474 |
| awslabs/mcp | python | large | large | 272427 | 0.453 s | 385.7 MiB | 602041 |
| baidu/DDParser | python | small | small | 8689 | 0.011 s | 19.2 MiB | 780557 |
| yt-dlp/yt-dlp | python | large | large | 201346 | 0.081 s | 134.1 MiB | 2482247 |
| anthropics/skills | python | medium | medium | 17061 | 0.020 s | 31.0 MiB | 834981 |
| scofield7419/Video-of-Thought | python | small | small | 7538 | 0.011 s | 19.7 MiB | 704217 |
| microsoft/markitdown | python | small | small | 7117 | 0.021 s | 17.9 MiB | 344685 |
| keras-team/keras-hub | python | large | large | 213794 | 0.142 s | 158.5 MiB | 1503611 |
| boto/boto3 | python | small | small | 6820 | 0.014 s | 20.8 MiB | 498559 |
| MichalGeyer/plug-and-play | python | small | small | 8194 | 0.011 s | 19.5 MiB | 730441 |
| paramiko/paramiko | python | medium | medium | 15278 | 0.018 s | 18.6 MiB | 851431 |
| AUTOMATIC1111/stable-diffusion-webui | python | medium | medium | 33074 | 0.030 s | 47.1 MiB | 1098649 |
| dflook/terraform-github-actions | python | small | small | 6828 | 0.014 s | 17.4 MiB | 497387 |
| nextlevelbuilder/ui-ux-pro-max-skill | python | medium | medium | 24510 | 0.135 s | 65.3 MiB | 182187 |
| simpleai-team/simpleai | python | small | small | 3118 | 0.050 s | 24.5 MiB | 62864 |
| Graphify-Labs/graphify | python | large | large | 91932 | 0.123 s | 160.1 MiB | 745583 |
| github/spec-kit | python | large | large | 75095 | 0.135 s | 152.3 MiB | 557981 |
| darknessomi/musicbox | python | small | small | 6772 | 0.014 s | 16.0 MiB | 468856 |
| otto-torino/django-baton | python | small | small | 3093 | 0.496 s | 42.3 MiB | 6238 |
| langchain-ai/langchain | python | large | large | 205996 | 0.224 s | 182.9 MiB | 920598 |
| piglei/ai-vocabulary-builder | python | small | small | 2172 | 0.008 s | 14.6 MiB | 256772 |
| Comfy-Org/ComfyUI | python | large | large | 256581 | 0.167 s | 248.4 MiB | 1533379 |
| pymc-devs/pymc | python | large | large | 51954 | 0.040 s | 64.6 MiB | 1303570 |
| ADLab-AutoDrive/BEVFusion | python | large | large | 109345 | 0.065 s | 102.4 MiB | 1678343 |
| HKUDS/AutoAgent | python | medium | medium | 13675 | 0.016 s | 23.4 MiB | 869206 |
| sehmaschine/django-filebrowser | python | small | small | 2586 | 0.010 s | 15.0 MiB | 268213 |
| ytdl-org/youtube-dl | python | large | large | 137578 | 0.087 s | 85.2 MiB | 1583882 |
| falconry/falcon | python | medium | medium | 26799 | 0.026 s | 34.8 MiB | 1034822 |
| browser-use/browser-use | python | medium | medium | 14734 | 0.028 s | 35.0 MiB | 519759 |
| tobymao/sqlglot | python | large | large | 72710 | 0.122 s | 144.4 MiB | 597384 |
| JesusFreke/lalboard | python | small | small | 4108 | 0.013 s | 13.8 MiB | 318495 |
| concept-graphs/concept-graphs | python | small | small | 8183 | 0.010 s | 15.9 MiB | 857206 |
| jiaaro/pydub | python | small | small | 2555 | 0.009 s | 12.6 MiB | 296528 |
| Panniantong/Agent-Reach | python | small | small | 8000 | 0.013 s | 22.4 MiB | 631045 |
| poljar/weechat-matrix | python | small | small | 8270 | 0.010 s | 15.1 MiB | 838760 |
| openai/whisper | python | small | small | 3257 | 0.011 s | 12.5 MiB | 297637 |
| harlanhong/CVPR2022-DaGAN | python | small | small | 6376 | 0.011 s | 18.1 MiB | 561909 |
| D4Vinci/Scrapling | python | medium | medium | 14643 | 0.035 s | 35.0 MiB | 421858 |
| Jakeschincariol/day-trader-skill | python | small | small | 7520 | 0.013 s | 18.5 MiB | 568375 |
| fastapi/fastapi | python | medium | medium | 31370 | 0.077 s | 90.8 MiB | 405518 |
| meituan-longcat/LongCat-Video | python | medium | medium | 10988 | 0.013 s | 20.3 MiB | 819185 |
| gcovr/gcovr | python | medium | medium | 15485 | 0.134 s | 228.2 MiB | 115535 |
| py2exe/py2exe | python | small | small | 3360 | 0.010 s | 12.7 MiB | 348232 |
| dataabc/weiboSpider | python | small | small | 2038 | 0.007 s | 11.4 MiB | 308827 |
| 51bitquant/binance_grid_trader | python | small | small | 6135 | 0.009 s | 14.9 MiB | 700126 |
| nvbn/thefuck | python | small | small | 5066 | 0.024 s | 18.3 MiB | 208808 |
| lovit/soynlp | python | small | small | 5991 | 0.009 s | 14.9 MiB | 630684 |
| xonsh/xonsh | python | large | large | 56432 | 0.126 s | 78.2 MiB | 447802 |
| 3b1b/manim | python | medium | medium | 21968 | 0.014 s | 21.8 MiB | 1586342 |
| odysseus-dev/odysseus | python | large | large | 244931 | 2.194 s | 646.3 MiB | 111655 |
| domlysz/BlenderGIS | python | medium | medium | 27046 | 0.017 s | 27.2 MiB | 1611252 |
| VoltaML/voltaML-fast-stable-diffusion | python | medium | medium | 24640 | 0.070 s | 94.6 MiB | 350112 |
| taehoonlee/tensornets | python | medium | medium | 12161 | 0.012 s | 21.9 MiB | 1015561 |
| aliyun/aliyun-oss-python-sdk | python | medium | medium | 14582 | 0.019 s | 28.2 MiB | 756859 |
| unclecode/crawl4ai | python | large | large | 67679 | 0.062 s | 82.6 MiB | 1096482 |
| 666ghj/MiroFish | python | medium | medium | 21160 | 0.019 s | 29.7 MiB | 1116817 |
| kartograph/kartograph.py | python | small | small | 3909 | 0.012 s | 12.8 MiB | 327890 |
| PeterL1n/RobustVideoMatting | python | small | small | 2784 | 0.011 s | 12.8 MiB | 257399 |
| fportantier/habu | python | small | small | 5945 | 0.010 s | 15.2 MiB | 595311 |
| platformio/platformio-core | python | medium | medium | 22152 | 0.017 s | 23.0 MiB | 1284217 |
| superdesigndev/treg | python | large | large | 133225 | 0.200 s | 234.6 MiB | 665899 |
| pwr-Solaar/Solaar | python | medium | medium | 31887 | 0.028 s | 40.5 MiB | 1143212 |
| kennbroorg/iKy | python | medium | medium | 13801 | 0.021 s | 28.6 MiB | 643100 |
| abi/screenshot-to-code | python | medium | medium | 11777 | 0.021 s | 29.6 MiB | 553164 |
| conan-io/conan | python | large | large | 51375 | 0.063 s | 72.3 MiB | 819950 |
| runesleo/x-reader | python | medium | medium | 11368 | 0.023 s | 21.8 MiB | 491635 |
| OpenBMB/VisRAG | python | large | large | 87412 | 0.064 s | 98.8 MiB | 1361331 |
| autonomousvision/stylegan-xl | python | medium | medium | 12009 | 0.014 s | 20.6 MiB | 885092 |
| usestrix/strix | python | medium | medium | 39946 | 0.435 s | 100.7 MiB | 91749 |
| RecursiveMAS/RecursiveMAS | python | medium | medium | 14723 | 0.018 s | 23.5 MiB | 822435 |
| saulpw/visidata | python | medium | medium | 33135 | 0.023 s | 37.8 MiB | 1443230 |
| hiyouga/LlamaFactory | python | medium | medium | 42248 | 0.036 s | 47.7 MiB | 1161311 |
| tensorflow/transform | python | medium | medium | 23648 | 0.027 s | 36.0 MiB | 877488 |
| ScottSloan/Bili23-Downloader | python | large | large | 53373 | 0.019 s | 29.5 MiB | 2753155 |
| oumi-ai/oumi | python | large | large | 79380 | 0.072 s | 88.3 MiB | 1102969 |
| cv-cat/XHS_ALL_IN_ONE | python | medium | medium | 17832 | 0.039 s | 37.7 MiB | 462307 |
| Alishahryar1/free-claude-code | python | large | large | 79409 | 0.121 s | 188.5 MiB | 653795 |
| asgeirtj/system_prompts_leaks | python | medium | medium | 32579 | 0.074 s | 52.3 MiB | 440196 |
| angr/angr | python | large | large | 278534 | 0.308 s | 307.9 MiB | 903387 |
| binary-husky/gpt_academic | python | medium | medium | 49008 | 0.145 s | 64.1 MiB | 338927 |
| spyder-ide/spyder | python | large | large | 160228 | 2.626 s | 841.3 MiB | 61020 |
| ansible/ansible | python | large | large | 105271 | 0.134 s | 112.5 MiB | 786457 |
| tox-dev/filelock | python | medium | medium | 14098 | 0.022 s | 34.7 MiB | 626998 |
| FoundationAgents/MetaGPT | python | large | large | 54195 | 0.043 s | 51.3 MiB | 1256170 |
| mem0ai/mem0 | python | large | large | 66570 | 0.130 s | 122.7 MiB | 514014 |
| HypothesisWorks/hypothesis | python | medium | medium | 37505 | 0.064 s | 62.3 MiB | 586855 |
| Kuaishou-OneRec/OpenOneRec | python | large | large | 141326 | 0.198 s | 218.4 MiB | 714036 |
| scikit-hep/awkward | python | large | large | 101342 | 0.199 s | 238.3 MiB | 509508 |
| MemPalace/mempalace | python | large | large | 84308 | 0.098 s | 124.8 MiB | 856087 |
| kivy/python-for-android | python | medium | medium | 14924 | 0.023 s | 23.5 MiB | 656357 |
| exo-explore/exo | python | large | large | 53116 | 0.078 s | 79.2 MiB | 680430 |
| ashawkey/stable-dreamfusion | python | medium | medium | 16497 | 0.022 s | 28.8 MiB | 735856 |
| fal-ai/fal | python | medium | medium | 37140 | 0.034 s | 38.1 MiB | 1099904 |
| wshobson/agents | python | medium | medium | 10398 | 0.030 s | 25.8 MiB | 342413 |
| apple-aiml-research/ml-ferret | python | medium | medium | 12013 | 0.019 s | 28.9 MiB | 624126 |
| LAION-AI/Open-Assistant | python | medium | medium | 36814 | 0.044 s | 54.7 MiB | 836679 |
| miniflux/v2 | go | medium | medium | 36633 | 0.051 s | 67.0 MiB | 715523 |
| NyaaPantsu/nyaa | go | medium | medium | 12014 | 0.169 s | 52.2 MiB | 71231 |
| ollama/ollama | go | large | large | 150969 | 0.198 s | 264.0 MiB | 762992 |
| anchore/syft | go | large | large | 73875 | 0.130 s | 142.2 MiB | 567531 |
| michaelsauter/crane | go | small | small | 3591 | 0.012 s | 14.4 MiB | 297085 |
| lib/pq | go | small | small | 7596 | 0.014 s | 22.6 MiB | 538427 |
| piotrnar/gocoin | go | large | large | 52453 | 0.241 s | 193.5 MiB | 217780 |
| ThreeDotsLabs/watermill | go | medium | medium | 14471 | 0.025 s | 33.1 MiB | 568510 |
| JuliusBrussee/caveman | go | large | large | 86647 | 0.173 s | 233.8 MiB | 499550 |
| gruntwork-io/terragrunt | go | large | large | 127399 | 0.289 s | 289.5 MiB | 441396 |
| faceair/clash-speedtest | go | small | small | 2703 | 0.009 s | 13.5 MiB | 309910 |
| google/go-cloud | go | medium | medium | 32581 | 0.042 s | 50.4 MiB | 778328 |
| safebucket/safebucket | go | medium | medium | 21214 | 0.041 s | 52.4 MiB | 522559 |
| fatedier/frp | go | medium | medium | 35256 | 0.046 s | 51.8 MiB | 771792 |
| gorse-io/gorse | go | medium | medium | 29787 | 0.049 s | 58.6 MiB | 607321 |
| samber/oops | go | small | small | 2233 | 0.015 s | 15.0 MiB | 145637 |
| syncthing/syncthing | go | large | large | 52846 | 0.090 s | 105.8 MiB | 586557 |
| etcd-io/bbolt | go | small | small | 8020 | 0.021 s | 27.7 MiB | 387294 |
| aarzilli/nucular | go | medium | medium | 15257 | 0.024 s | 23.8 MiB | 633681 |
| gohugoio/hugo | go | large | large | 92681 | 0.214 s | 118.6 MiB | 432094 |
| SpecterOps/AzureHound | go | medium | medium | 16036 | 0.028 s | 30.0 MiB | 577596 |
| gin-gonic/gin | go | small | small | 5364 | 0.028 s | 25.0 MiB | 189186 |
| gomodule/redigo | go | small | small | 2840 | 0.009 s | 14.4 MiB | 310870 |
| junegunn/fzf | go | medium | medium | 22956 | 0.030 s | 31.1 MiB | 771608 |
| tmc/langchaingo | go | medium | medium | 44487 | 0.076 s | 74.7 MiB | 586111 |
| reviewdog/reviewdog | go | small | small | 8072 | 0.022 s | 25.5 MiB | 368045 |
| element-hq/dendrite | go | large | large | 86596 | 0.168 s | 101.6 MiB | 514402 |
| netdata/netdata | go | large | large | 448018 | 2.099 s | 906.2 MiB | 213405 |
| tidwall/tile38 | go | medium | medium | 22106 | 0.027 s | 31.0 MiB | 824808 |
| caddyserver/caddy | go | large | large | 50918 | 0.082 s | 74.6 MiB | 617959 |
| cloudnative-pg/cloudnative-pg | go | large | large | 73516 | 0.107 s | 139.6 MiB | 688656 |
| failsafe-security/artex | go | large | large | 53230 | 0.076 s | 109.2 MiB | 699595 |
| nektos/act | go | medium | medium | 15602 | 0.032 s | 35.9 MiB | 483250 |
| real-web-world/hh-lol-prophet | go | small | small | 3995 | 0.008 s | 12.2 MiB | 527114 |
| prometheus/prometheus | go | large | large | 120405 | 0.221 s | 272.2 MiB | 545870 |
| gokcehan/lf | go | medium | medium | 10456 | 0.012 s | 20.1 MiB | 846991 |
| gotomicro/ego | go | medium | medium | 11757 | 0.020 s | 25.2 MiB | 574894 |
| traefik/traefik | go | large | large | 56672 | 0.220 s | 243.8 MiB | 258185 |
| goksan/statusnook | go | medium | medium | 17108 | 0.023 s | 27.2 MiB | 733466 |
| usememos/memos | go | medium | medium | 47702 | 0.166 s | 180.2 MiB | 287249 |
| flannel-io/flannel | go | medium | medium | 10364 | 0.020 s | 21.1 MiB | 516258 |
| v2fly/geoip | go | small | small | 2468 | 0.011 s | 12.5 MiB | 224069 |
| rclone/rclone | go | large | large | 199125 | 0.183 s | 214.8 MiB | 1088754 |
| sosedoff/pgweb | go | small | small | 3504 | 0.539 s | 50.9 MiB | 6497 |
| qifengzhang007/GinSkeleton | go | small | small | 4914 | 0.022 s | 25.6 MiB | 223473 |
| router-for-me/CLIProxyAPI | go | large | large | 332082 | 0.817 s | 730.2 MiB | 406383 |
| go-gitea/gitea | go | large | large | 262121 | 0.293 s | 329.7 MiB | 895345 |
| hybridgroup/gobot | go | large | large | 54354 | 0.060 s | 69.7 MiB | 900073 |
| multica-ai/multica | go | large | large | 290550 | 1.164 s | 962.0 MiB | 249653 |
| alibaba/open-code-review | go | medium | medium | 37725 | 0.095 s | 125.0 MiB | 397064 |
| goplus/xgo | go | medium | medium | 37665 | 0.073 s | 43.8 MiB | 514856 |
| netxfly/sec-dev-in-action-src | go | medium | medium | 13151 | 1.281 s | 187.9 MiB | 10263 |
| wagoodman/dive | go | small | small | 8289 | 0.015 s | 21.6 MiB | 544515 |
| certimate-go/certimate | go | large | large | 88718 | 0.173 s | 145.8 MiB | 512444 |
| etcd-io/etcd | go | large | large | 76188 | 0.108 s | 135.2 MiB | 702660 |
| QuantumNous/new-api | go | large | large | 162009 | 0.279 s | 302.2 MiB | 580607 |
| ethereum/go-ethereum | go | large | large | 184759 | 4.785 s | 305.8 MiB | 38613 |
| kubernetes-sigs/kubebuilder | go | medium | medium | 34794 | 0.110 s | 80.6 MiB | 315372 |
| prometheus/statsd_exporter | go | small | small | 2987 | 0.030 s | 17.7 MiB | 98736 |
| MHSanaei/3x-ui | go | large | large | 96257 | 0.261 s | 242.0 MiB | 368162 |
| runatlantis/atlantis | go | medium | medium | 37686 | 0.619 s | 132.5 MiB | 60904 |
| mudler/LocalRecall | go | small | small | 7873 | 0.017 s | 24.6 MiB | 464172 |
| bitnami/sealed-secrets | go | small | small | 2947 | 0.014 s | 20.2 MiB | 203852 |
| AlistGo/alist | go | large | large | 100905 | 0.066 s | 96.2 MiB | 1534233 |
| google/pprof | go | medium | medium | 12913 | 0.063 s | 29.5 MiB | 205287 |
| sijms/go-ora | go | large | large | 242193 | 2.284 s | 1567.8 MiB | 106024 |
| hashicorp/terraform | go | large | large | 182287 | 0.754 s | 421.5 MiB | 241698 |
| gtsteffaniak/filebrowser | go | large | large | 72016 | 6.911 s | 204.2 MiB | 10420 |
| bqlpfy/flux-panel | go | large | large | 52230 | 0.094 s | 67.6 MiB | 552946 |
| gogs/gogs | go | large | large | 60526 | 0.174 s | 162.8 MiB | 347027 |
| quexten/goldwarden | go | small | small | 8899 | 0.028 s | 18.9 MiB | 319439 |
| v2ray/v2ray-core | go | medium | medium | 30798 | 0.100 s | 70.7 MiB | 306589 |
| mark3labs/mcp-go | go | medium | medium | 26116 | 0.090 s | 84.2 MiB | 290521 |
| twpayne/go-geom | go | small | small | 7119 | 0.023 s | 22.5 MiB | 313427 |
| mvdan/sh | go | medium | medium | 19616 | 0.038 s | 34.6 MiB | 516614 |
| charmbracelet/bubbletea | go | small | small | 9634 | 0.022 s | 17.0 MiB | 435634 |
| spf13/cobra | go | small | small | 5165 | 0.019 s | 18.3 MiB | 275728 |
| hashicorp/raft | go | small | small | 8243 | 0.066 s | 22.0 MiB | 125025 |
| rcrowley/go-tigertonic | go | small | small | 2117 | 0.012 s | 14.2 MiB | 172709 |
| danielmiessler/Fabric | go | medium | medium | 21384 | 0.124 s | 42.0 MiB | 172003 |
| kubernetes-sigs/external-dns | go | medium | medium | 29680 | 0.106 s | 115.3 MiB | 279793 |
| redcode-labs/Coldfire | go | small | small | 2059 | 0.016 s | 10.7 MiB | 126017 |
| yliu7949/KouShare-dl | go | small | small | 3562 | 0.013 s | 12.7 MiB | 281866 |
| smallstep/certificates | go | medium | medium | 39381 | 0.185 s | 129.1 MiB | 212463 |
| schollz/croc | go | medium | medium | 28555 | 0.079 s | 53.6 MiB | 361296 |
| dinedal/textql | go | small | small | 4194 | 0.013 s | 13.6 MiB | 325552 |
| onsi/ginkgo | go | medium | medium | 18114 | 0.076 s | 50.1 MiB | 238660 |
| itzg/mc-router | go | small | small | 6165 | 0.015 s | 18.4 MiB | 414479 |
| charmbracelet/bubbles | go | small | small | 7333 | 0.035 s | 17.3 MiB | 211409 |
| vishen/go-chromecast | go | small | small | 5089 | 0.028 s | 14.5 MiB | 181868 |
| teamhanko/hanko | go | medium | medium | 31304 | 0.066 s | 60.4 MiB | 473743 |
| zombiezen/go-sqlite | go | small | small | 6623 | 0.016 s | 16.8 MiB | 426956 |
| gofiber/fiber | go | medium | medium | 40395 | 0.068 s | 97.8 MiB | 597882 |
| evilmartians/lefthook | go | small | small | 7957 | 0.016 s | 23.4 MiB | 487414 |
| go-gorm/gorm | go | medium | medium | 12497 | 0.036 s | 42.9 MiB | 349896 |
| google/badwolf | go | medium | medium | 12683 | 0.024 s | 28.2 MiB | 523240 |
| securego/gosec | go | medium | medium | 37606 | 0.039 s | 40.5 MiB | 964108 |
| HoudiniGraphql/houdini | go | medium | medium | 29044 | 0.115 s | 69.3 MiB | 253621 |
| GoAdminGroup/go-admin | go | medium | medium | 37153 | 0.349 s | 100.8 MiB | 106573 |
| docker/compose | go | medium | medium | 31304 | 0.102 s | 74.9 MiB | 306984 |
| pgmq/pgmq | sql | medium | medium | 10854 | 0.058 s | 52.1 MiB | 187239 |
| oracle-samples/db-sample-schemas | sql | large | large | 110419 | 0.189 s | 337.1 MiB | 584958 |
| BrentOzarULTD/SQL-Server-First-Responder-Kit | sql | large | large | 137263 | 0.223 s | 398.9 MiB | 616602 |
| olahallengren/sql-server-maintenance-solution | sql | medium | medium | 20808 | 0.053 s | 124.5 MiB | 390275 |
| smpetersgithub/AdvancedSQLPuzzles | sql | medium | medium | 11192 | 0.025 s | 35.0 MiB | 450295 |
| chinnonsantos/sql-paises-estados-cidades | sql | medium | medium | 18097 | 0.111 s | 197.4 MiB | 163373 |
| openmaptiles/openmaptiles | sql | medium | medium | 10411 | 0.023 s | 43.0 MiB | 461181 |
| pgpartman/pg_partman | sql | large | large | 156326 | 0.422 s | 319.0 MiB | 370256 |
| lerocha/chinook-database | sql | large | large | 173602 | 0.243 s | 782.2 MiB | 713896 |
| rin-nas/postgresql-patterns-library | sql | medium | medium | 12411 | 0.022 s | 26.3 MiB | 557730 |
| postgis/postgis | sql | medium | medium | 29736 | 0.339 s | 191.3 MiB | 87632 |
| darold/pgFormatter | sql | large | large | 310653 | 0.656 s | 526.5 MiB | 473512 |
| NikolayS/PgQue | sql | medium | medium | 34478 | 0.161 s | 73.8 MiB | 214418 |
| tanelpoder/tpt-oracle | sql | large | large | 100830 | 0.718 s | 803.2 MiB | 140393 |
| erikdarlingdata/DarlingData | sql | large | large | 145386 | 0.430 s | 358.4 MiB | 338024 |
| NixOS/hydra | sql | medium | medium | 38904 | 0.690 s | 131.4 MiB | 56421 |
| amachanic/sp_whoisactive | sql | medium | medium | 14923 | 0.040 s | 90.6 MiB | 374612 |
| microsoft/fhir-server | sql | large | large | 335344 | 1.524 s | 760.9 MiB | 220008 |
| cahyadsn/wilayah | sql | large | large | 509905 | 1.926 s | 1115.3 MiB | 264791 |
| utPLSQL/utPLSQL | sql | small | small | 2769 | 0.044 s | 18.3 MiB | 63634 |
| NikolayS/postgres_dba | sql | small | small | 2900 | 0.016 s | 23.4 MiB | 178233 |
| trickerer/Trinity-Bots | sql | medium | medium | 28859 | 0.203 s | 258.5 MiB | 141952 |
| theory/pgtap | sql | small | small | 4990 | 0.150 s | 87.1 MiB | 33365 |
| starkfell/100DaysOfIaC | sql | small | small | 5460 | 0.052 s | 47.0 MiB | 105555 |
| aquametalabs/aquameta | sql | small | small | 4742 | 0.051 s | 27.3 MiB | 93348 |
| jOOQ/sakila | sql | large | large | 928489 | 6.313 s | 7047.4 MiB | 147083 |
| microsoft/Windows-appsample-customers-orders-database | sql | medium | medium | 16236 | 0.069 s | 81.6 MiB | 234110 |
| dbkangaroo/kangaroo | sql | large | large | 141672 | 4.866 s | 1604.2 MiB | 29114 |
| mqttsnet/thinglinks | sql | medium | medium | 11692 | 2.890 s | 496.6 MiB | 4046 |
| marcingminski/sqlwatch | sql | medium | medium | 14828 | 0.068 s | 30.0 MiB | 219459 |
| lorint/AdventureWorks-for-Postgres | sql | small | small | 2732 | 0.054 s | 29.7 MiB | 50324 |
| 3dcitydb/3dcitydb | sql | small | small | 2899 | 0.030 s | 22.8 MiB | 95279 |
| geocompass/pg-coordtransform | sql | small | small | 2117 | 0.020 s | 15.1 MiB | 104188 |
| tSQLt-org/tSQLt | sql | medium | medium | 24792 | 0.031 s | 63.6 MiB | 795398 |
| pljson/pljson | sql | small | small | 8422 | 0.114 s | 36.3 MiB | 74162 |
| andrelugomes/digital-innovation-one | sql | medium | medium | 11873 | 0.032 s | 20.0 MiB | 376860 |
| Abstrct/Schemaverse | sql | small | small | 9141 | 0.391 s | 66.2 MiB | 23354 |
| basedosdados/sdk | sql | medium | medium | 19773 | 0.066 s | 44.1 MiB | 299285 |
| pgpointcloud/pointcloud | sql | medium | medium | 40779 | 0.866 s | 1125.7 MiB | 47107 |
| pgq/pgq | sql | small | small | 3223 | 0.055 s | 19.3 MiB | 58481 |
| pgMemento/pgMemento | sql | small | small | 6727 | 0.053 s | 27.2 MiB | 127385 |
| siqichen-usc/LeetCode-SQL-Summary | sql | small | small | 4664 | 0.022 s | 20.9 MiB | 214163 |
| bnagy/cgasm | sql | large | large | 53520 | 0.035 s | 46.5 MiB | 1514835 |
| postgis/h3-pg | sql | small | small | 5558 | 0.026 s | 30.7 MiB | 217013 |
| czwbig/Tmall_JavaEE | sql | medium | medium | 29551 | 0.118 s | 248.5 MiB | 251333 |
| Hameds/IranCountryDivisions | sql | large | large | 1047837 | 2.262 s | 5892.9 MiB | 463156 |
| powa-team/pg_qualstats | sql | small | small | 3342 | 0.021 s | 24.0 MiB | 156002 |
| MontageD/nuxt-maopingshou | sql | small | small | 6565 | 0.050 s | 78.5 MiB | 130482 |
| babelfish-for-postgresql/babelfish_extensions | sql | large | large | 178071 | 1.476 s | 682.5 MiB | 120627 |
| xocolatl/periods | sql | small | small | 9680 | 0.020 s | 41.3 MiB | 483597 |
| DavidSchanzer/Sql-Server-DBA-Toolbox | sql | medium | medium | 21541 | 0.026 s | 62.8 MiB | 814380 |
| oraclebase/dba | sql | small | small | 7940 | 0.015 s | 22.7 MiB | 515966 |
| Dogkann/sql-calisma-ornekleri | sql | small | small | 9401 | 0.027 s | 60.5 MiB | 342819 |
| pgflow-dev/pgflow | sql | medium | medium | 20392 | 0.261 s | 93.4 MiB | 77984 |
| microsoft/Azure_Synapse_Toolbox | sql | small | small | 3543 | 0.092 s | 20.6 MiB | 38521 |
| supabase/splinter | sql | small | small | 4200 | 0.143 s | 38.0 MiB | 29356 |
| OHDSI/Vocabulary-v5.0 | sql | large | large | 157440 | 0.314 s | 358.2 MiB | 501390 |
| hasura/graphql-bench | sql | medium | medium | 39402 | 0.577 s | 726.7 MiB | 68293 |
| pgspider/sqlite_fdw | sql | large | large | 75081 | 0.496 s | 398.2 MiB | 151255 |
| drobcosta/digital_innovation_one | sql | small | small | 4057 | 0.146 s | 100.6 MiB | 27819 |
| vibhorkum/pg_background | sql | small | small | 6064 | 0.020 s | 30.2 MiB | 301533 |
| crtsh/certwatch_db | sql | small | small | 4476 | 0.022 s | 36.9 MiB | 200696 |
| NikolayS/pg_ash | sql | medium | medium | 22488 | 0.078 s | 68.0 MiB | 289668 |
| ether-camp/ethereum-harmony | sql | large | large | 143336 | 0.272 s | 443.6 MiB | 527653 |
| supabase-community/supabase-graphql-example | sql | small | small | 2805 | 0.016 s | 25.3 MiB | 177618 |
| wuchong/flink-sql-demo | sql | small | small | 5017 | 0.012 s | 27.2 MiB | 433462 |
| TexanInParis/Effective-SQL | sql | large | large | 110136 | 1.401 s | 3294.3 MiB | 78585 |
| pgspider/parquet_s3_fdw | sql | medium | medium | 27272 | 0.151 s | 215.2 MiB | 180376 |
| sivers/sivers | sql | small | small | 5372 | 0.030 s | 37.0 MiB | 178965 |
| jeesun/oauthserver | sql | large | large | 242903 | 1.065 s | 2742.1 MiB | 227973 |
| rrg92/sqlserver-lib | sql | small | small | 8326 | 0.017 s | 24.8 MiB | 492645 |
| cseagle/fREedom | sql | small | small | 3477 | 0.016 s | 27.0 MiB | 219423 |
| stac-utils/pgstac | sql | large | large | 235203 | 0.334 s | 317.7 MiB | 703420 |
| yudaocode/yudao-boot-mini | sql | large | large | 58668 | 1.086 s | 2877.7 MiB | 54017 |
| orbisgis/h2gis | sql | small | small | 8342 | 0.134 s | 233.9 MiB | 62162 |
| journeyapps/node-sqlcipher | sql | medium | medium | 10003 | 0.081 s | 166.4 MiB | 124022 |
| czwbig/Tmall_SSM | sql | medium | medium | 14694 | 0.251 s | 250.5 MiB | 58527 |
| deajan/osync | shell | medium | medium | 18782 | 0.024 s | 42.5 MiB | 792301 |
| ohmyzsh/ohmyzsh | shell | medium | medium | 26488 | 0.031 s | 31.1 MiB | 855887 |
| msitarzewski/agency-agents | shell | small | small | 4429 | 0.012 s | 15.8 MiB | 362146 |
| telekom-security/tpotce | shell | small | small | 3001 | 0.024 s | 21.6 MiB | 125493 |
| nvm-sh/nvm | shell | small | small | 7190 | 0.020 s | 19.9 MiB | 359066 |
| tw93/Mole | shell | large | large | 50452 | 0.051 s | 63.2 MiB | 985274 |
| frankbria/ralph-claude-code | shell | medium | medium | 10174 | 0.015 s | 21.6 MiB | 677606 |
| pi-hole/pi-hole | shell | small | small | 4867 | 0.016 s | 22.2 MiB | 302678 |
| getsentry/self-hosted | shell | small | small | 2308 | 0.010 s | 14.9 MiB | 232414 |
| romkatv/powerlevel10k | shell | medium | medium | 14978 | 0.023 s | 27.5 MiB | 651528 |
| dockur/windows | shell | medium | medium | 12602 | 0.014 s | 24.3 MiB | 885695 |
| Danilop95/Proxmox-Enhanced-Configuration-Utility | shell | small | small | 5681 | 0.015 s | 18.3 MiB | 390893 |
| ublue-os/bazzite | shell | small | small | 2461 | 0.017 s | 15.1 MiB | 144762 |
| acmesh-official/acme.sh | shell | large | large | 52037 | 0.035 s | 34.7 MiB | 1471089 |
| omacom/omarchy | shell | medium | medium | 10372 | 0.260 s | 82.2 MiB | 39927 |
| testssl/testssl.sh | shell | medium | medium | 23746 | 0.088 s | 40.9 MiB | 269310 |
| kunchenguid/firstmate | shell | large | large | 103158 | 0.180 s | 174.2 MiB | 571684 |
| RROrg/rr | shell | small | small | 6394 | 0.019 s | 22.4 MiB | 337706 |
| community-scripts/ProxmoxVE | shell | large | large | 110490 | 0.050 s | 45.1 MiB | 2221625 |
| conversun/fnos-apps | shell | medium | medium | 15578 | 0.041 s | 19.3 MiB | 384001 |
| 233boy/v2ray | shell | small | small | 2757 | 0.009 s | 12.4 MiB | 324240 |
| hwdsl2/setup-ipsec-vpn | shell | small | small | 6430 | 0.011 s | 18.0 MiB | 600897 |
| xiaoyaDev/xiaoya-alist | shell | small | small | 9319 | 0.414 s | 90.3 MiB | 22496 |
| OthmanAdi/planning-with-files | shell | large | large | 56626 | 0.084 s | 87.6 MiB | 675273 |
| mbadolato/iTerm2-Color-Schemes | shell | large | large | 83337 | 0.183 s | 97.2 MiB | 454153 |
| prasanthrangan/hyprdots | shell | small | small | 3832 | 0.012 s | 16.3 MiB | 315977 |
| yuaotian/go-cursor-help | shell | small | small | 4186 | 0.013 s | 17.8 MiB | 321027 |
| HariSekhon/DevOps-Bash-tools | shell | large | large | 65117 | 0.041 s | 34.4 MiB | 1581676 |
| six2dez/reconftw | shell | medium | medium | 14298 | 0.015 s | 29.8 MiB | 959005 |
| zsh-users/zsh-syntax-highlighting | shell | small | small | 4313 | 0.012 s | 13.7 MiB | 365216 |
| mack-a/v2ray-agent | shell | medium | medium | 26985 | 0.036 s | 58.5 MiB | 749093 |
| teddysun/shadowsocks_install | shell | small | small | 3512 | 0.010 s | 14.9 MiB | 361219 |
| huifer/WellAlly-health | shell | small | small | 5098 | 0.014 s | 19.1 MiB | 369889 |
| v1s1t0r1sh3r3/airgeddon | shell | medium | medium | 30345 | 0.040 s | 43.9 MiB | 755793 |
| spaceship-prompt/spaceship-prompt | shell | small | small | 3047 | 0.011 s | 14.9 MiB | 269850 |
| grahampugh/erase-install | shell | small | small | 3946 | 0.012 s | 14.4 MiB | 321270 |
| pivpn/pivpn | shell | small | small | 5800 | 0.011 s | 16.6 MiB | 542187 |
| docker-mailserver/docker-mailserver | shell | small | small | 3805 | 0.011 s | 14.0 MiB | 350136 |
| hex/claude-council | shell | small | small | 5611 | 0.017 s | 24.4 MiB | 323206 |
| linux-surface/linux-surface | shell | small | small | 2488 | 0.008 s | 14.2 MiB | 307832 |
| kossakovsky/selfhost-ai | shell | small | small | 4950 | 0.011 s | 17.5 MiB | 432670 |
| SuperManito/LinuxMirrors | shell | medium | medium | 20653 | 0.018 s | 26.8 MiB | 1159885 |
| eylenburg/linoffice | shell | small | small | 4336 | 0.011 s | 17.4 MiB | 399608 |
| termux/termux-packages | shell | large | large | 104500 | 0.259 s | 76.4 MiB | 404210 |
| attogram/bash-screensavers | shell | small | small | 2517 | 0.008 s | 11.5 MiB | 322076 |
| ohmybash/oh-my-bash | shell | medium | medium | 22736 | 0.018 s | 26.8 MiB | 1244518 |
| z-shell/zi | shell | small | small | 9723 | 0.020 s | 29.6 MiB | 494287 |
| woniuzfb/aios | shell | large | large | 129386 | 0.165 s | 185.5 MiB | 782087 |
| zplug/zplug | shell | small | small | 4121 | 0.009 s | 13.2 MiB | 471333 |
| mishakorzik/AllHackingTools | shell | small | small | 7720 | 0.020 s | 22.8 MiB | 381453 |
| 1N3/Sn1per | shell | small | small | 7782 | 0.022 s | 27.7 MiB | 348855 |
| sorin-ionescu/prezto | shell | small | small | 2019 | 0.009 s | 12.4 MiB | 216271 |
| kaldi-asr/kaldi | shell | large | large | 298400 | 0.548 s | 445.7 MiB | 544050 |
| Bash-it/bash-it | shell | medium | medium | 16534 | 0.021 s | 20.0 MiB | 780794 |
| shibco/ableton-linux | shell | medium | medium | 35056 | 0.032 s | 35.0 MiB | 1084532 |
| bin456789/reinstall | shell | medium | medium | 11253 | 0.048 s | 26.9 MiB | 234570 |
| juewuy/ShellCrash | shell | medium | medium | 12514 | 0.013 s | 20.2 MiB | 955477 |
| google/oss-fuzz | shell | medium | medium | 29786 | 0.148 s | 82.4 MiB | 201483 |
| MariaDB/mariadb-docker | shell | medium | medium | 14149 | 0.017 s | 26.3 MiB | 822353 |
| Dicklesworthstone/claude_code_agent_farm | shell | medium | medium | 10035 | 0.011 s | 17.3 MiB | 938966 |
| wnlen/clash-for-linux | shell | medium | medium | 18472 | 0.020 s | 32.9 MiB | 910188 |
| RetroPie/RetroPie-Setup | shell | medium | medium | 25726 | 0.106 s | 34.7 MiB | 243503 |
| Gogh-Co/Gogh | shell | large | large | 52137 | 0.050 s | 37.4 MiB | 1033813 |
| armbian/build | shell | medium | medium | 26503 | 0.112 s | 44.7 MiB | 237156 |
| ChrisTitusTech/linutil | shell | medium | medium | 13361 | 0.049 s | 33.7 MiB | 271659 |
| Eric86777/vps-tcp-tune | shell | medium | medium | 23893 | 0.045 s | 37.1 MiB | 529900 |
| Aegrah/PANIX | shell | medium | medium | 15461 | 0.025 s | 24.0 MiB | 626360 |
| PeonPing/peon-ping | shell | medium | medium | 14796 | 0.029 s | 29.4 MiB | 512840 |
| akinomyoga/ble.sh | shell | large | large | 63530 | 0.040 s | 73.2 MiB | 1587312 |
| GameServerManagers/LinuxGSM | shell | medium | medium | 20397 | 0.021 s | 26.0 MiB | 988149 |
| ToyoDAdoubi/doubi | shell | medium | medium | 20546 | 0.022 s | 28.4 MiB | 943379 |
| hestiacp/hestiacp | shell | medium | medium | 16485 | 0.045 s | 52.5 MiB | 366872 |
| AryanVBW/LinuxDroid | shell | medium | medium | 17958 | 0.016 s | 17.2 MiB | 1094413 |
| nyldn/claude-octopus | shell | large | large | 76529 | 0.123 s | 103.5 MiB | 621574 |
| sno-ai/sno-station-skills | shell | medium | medium | 10149 | 0.025 s | 34.0 MiB | 406166 |
| bitnami/containers | shell | large | large | 230403 | 0.218 s | 151.9 MiB | 1059298 |
| fluffypony/dothething | shell | medium | medium | 11317 | 0.010 s | 13.7 MiB | 1169263 |
| jedi4ever/veewee | shell | medium | medium | 16531 | 0.080 s | 29.8 MiB | 207715 |
| leebaird/discover | shell | medium | medium | 25427 | 0.111 s | 47.5 MiB | 228056 |
| BrowserBox/BrowserBox | shell | medium | medium | 10110 | 0.027 s | 24.5 MiB | 380424 |
| e-m-b-a/emba | shell | medium | medium | 38773 | 0.030 s | 31.4 MiB | 1276306 |
| pexoai/pexo-skills | shell | medium | medium | 16182 | 0.019 s | 25.0 MiB | 853903 |
| kejilion/sh | shell | large | large | 217024 | 0.216 s | 258.9 MiB | 1006034 |
| SamNet-dev/MTProxyMax | shell | medium | medium | 20039 | 0.042 s | 36.1 MiB | 480598 |
| scop/bash-completion | shell | medium | medium | 25796 | 0.030 s | 29.2 MiB | 874247 |
| replicatedhq/kURL | shell | large | large | 208436 | 0.292 s | 264.8 MiB | 713194 |
| StressOzz/Zapret-Manager | shell | large | large | 156213 | 0.026 s | 50.5 MiB | 5991026 |
| bioconda/bioconda-recipes | shell | large | large | 95323 | 0.551 s | 133.9 MiB | 173033 |
| centminmod/centminmod | shell | large | large | 117059 | 0.125 s | 135.8 MiB | 933009 |
| lavabit/robox | shell | large | large | 67914 | 0.077 s | 61.9 MiB | 886138 |
| Cloud-Wala-Banda/Labs-Solutions | shell | large | large | 55577 | 0.049 s | 54.8 MiB | 1132747 |
| Dicklesworthstone/agentic_coding_flywheel_setup | shell | large | large | 123502 | 0.189 s | 226.2 MiB | 655133 |
| zoddDev/dotfiles | shell | medium | medium | 18213 | 0.242 s | 22.7 MiB | 75408 |
| Gentleman-Programming/Gentleman.Dots | shell | medium | medium | 21610 | 0.057 s | 42.3 MiB | 378035 |
| dragoonDorise/EmuDeck | shell | medium | medium | 23171 | 0.034 s | 38.5 MiB | 672755 |
| Chachamaru127/claude-code-harness | shell | medium | medium | 38205 | 0.102 s | 96.0 MiB | 372984 |
| linuxeye/lnmp | shell | medium | medium | 14935 | 0.018 s | 25.1 MiB | 844405 |
| alexbelgium/hassio-addons | shell | medium | medium | 16048 | 0.049 s | 24.5 MiB | 327515 |
| matryer/xbar-plugins | shell | medium | medium | 18045 | 0.031 s | 36.6 MiB | 581550 |
| oneinstack/oneinstack | shell | medium | medium | 19691 | 0.025 s | 29.2 MiB | 800898 |
| keystonejs/keystone | typescript-javascript | large | large | 64285 | 0.078 s | 82.0 MiB | 825783 |
| open-slide/open-slide | typescript-javascript | large | large | 125745 | 0.066 s | 96.9 MiB | 1912748 |
| usekaneo/kaneo | typescript-javascript | large | large | 252983 | 0.306 s | 242.0 MiB | 825515 |
| vercel/next.js | typescript-javascript | large | large | 1148860 | 17.757 s | 1910.3 MiB | 64699 |
| shadcn-ui/ui | typescript-javascript | large | large | 415871 | 0.473 s | 414.6 MiB | 879051 |
| zuiidea/antd-admin | typescript-javascript | medium | medium | 10417 | 0.019 s | 26.2 MiB | 546505 |
| react/create-react-app | typescript-javascript | large | large | 56349 | 0.083 s | 115.7 MiB | 678291 |
| mui/material-ui | typescript-javascript | large | large | 577674 | 2.599 s | 441.2 MiB | 222274 |
| margelo/react-native-vision-camera | typescript-javascript | medium | medium | 12773 | 0.045 s | 29.4 MiB | 285772 |
| ChatGPTNextWeb/NextChat | typescript-javascript | medium | medium | 37605 | 0.053 s | 42.2 MiB | 706142 |
| pmndrs/use-gesture | typescript-javascript | small | small | 5588 | 0.015 s | 18.6 MiB | 382974 |
| Ovyerus/prismaliser | typescript-javascript | small | small | 4203 | 0.388 s | 164.9 MiB | 10830 |
| meta/docusaurus | typescript-javascript | large | large | 55436 | 0.100 s | 68.3 MiB | 554868 |
| aws-amplify/amplify-js | typescript-javascript | large | large | 60232 | 0.138 s | 122.3 MiB | 436484 |
| makeplane/plane | typescript-javascript | large | large | 212939 | 0.348 s | 212.1 MiB | 611196 |
| projectstorm/react-diagrams | typescript-javascript | small | small | 8098 | 0.013 s | 18.5 MiB | 624717 |
| SyntaxUI/syntaxui | typescript-javascript | medium | medium | 10674 | 0.013 s | 18.3 MiB | 822939 |
| miurla/morphic | typescript-javascript | medium | medium | 41880 | 0.033 s | 51.1 MiB | 1251172 |
| tldraw/signia | typescript-javascript | small | small | 2556 | 0.011 s | 17.4 MiB | 238643 |
| tldraw/tldraw | typescript-javascript | large | large | 271441 | 0.253 s | 288.3 MiB | 1074650 |
| maotoumao/MusicFreeDesktop | typescript-javascript | medium | medium | 21206 | 0.028 s | 24.4 MiB | 759177 |
| ayastreb/money-tracker | typescript-javascript | small | small | 6968 | 0.012 s | 17.3 MiB | 564129 |
| TanStack/query | typescript-javascript | large | large | 82121 | 0.233 s | 151.9 MiB | 352369 |
| webstudio-is/webstudio | typescript-javascript | large | large | 423435 | 0.474 s | 441.7 MiB | 893212 |
| victoralvesf/aonsoku | typescript-javascript | medium | medium | 33933 | 0.039 s | 37.0 MiB | 880751 |
| fireproof-storage/fireproof | typescript-javascript | medium | medium | 33763 | 0.039 s | 56.6 MiB | 864569 |
| benawad/dogehouse | typescript-javascript | medium | medium | 34873 | 2.337 s | 184.7 MiB | 14919 |
| reactive-resume/reactive-resume | typescript-javascript | large | large | 219098 | 0.279 s | 236.0 MiB | 785882 |
| xitanggg/open-resume | typescript-javascript | small | small | 6116 | 0.008 s | 15.7 MiB | 751371 |
| payloadcms/payload | typescript-javascript | large | large | 415874 | 2.763 s | 668.2 MiB | 150504 |
| radix-ui/themes | typescript-javascript | medium | medium | 15714 | 0.022 s | 28.8 MiB | 708299 |
| OnsenUI/OnsenUI | typescript-javascript | medium | medium | 36420 | 0.043 s | 56.6 MiB | 850032 |
| AykutSarac/jsoncrack.com | typescript-javascript | small | small | 8237 | 0.012 s | 19.9 MiB | 709324 |
| uber/react-vis | typescript-javascript | medium | medium | 18648 | 0.022 s | 28.3 MiB | 848651 |
| code-forge-io/react-router-devtools | typescript-javascript | medium | medium | 18600 | 0.037 s | 24.8 MiB | 499626 |
| prevwong/craft.js | typescript-javascript | medium | medium | 10958 | 0.307 s | 123.6 MiB | 35746 |
| chvin/react-tetris | typescript-javascript | small | small | 3010 | 0.210 s | 32.0 MiB | 14312 |
| react-cosmos/react-cosmos | typescript-javascript | medium | medium | 19848 | 0.032 s | 33.7 MiB | 614390 |
| stackworx/formik-mui | typescript-javascript | small | small | 2978 | 0.008 s | 15.3 MiB | 353002 |
| xyflow/xyflow | typescript-javascript | medium | medium | 45226 | 0.040 s | 40.0 MiB | 1137375 |
| Gamote/lottie-react | typescript-javascript | small | small | 5230 | 0.013 s | 21.5 MiB | 398196 |
| omeralpi/shadcn-phone-input | typescript-javascript | small | small | 2583 | 0.007 s | 13.8 MiB | 348070 |
| react-toolbox/react-toolbox | typescript-javascript | medium | medium | 19470 | 0.023 s | 32.9 MiB | 854533 |
| garmeeh/next-seo | typescript-javascript | medium | medium | 22815 | 0.025 s | 34.0 MiB | 897620 |
| mat-sz/filedrop | typescript-javascript | small | small | 3939 | 0.012 s | 15.6 MiB | 330910 |
| markdoc/markdoc | typescript-javascript | small | small | 8194 | 0.015 s | 21.6 MiB | 556587 |
| LottieFiles/dotlottie-web | typescript-javascript | medium | medium | 17093 | 0.033 s | 39.0 MiB | 521889 |
| appbaseio/dejavu | typescript-javascript | small | small | 6905 | 0.014 s | 16.8 MiB | 479915 |
| stoatchat/for-legacy-web | typescript-javascript | medium | medium | 28511 | 0.785 s | 212.9 MiB | 36340 |
| jaredpalmer/formik | typescript-javascript | small | small | 8487 | 0.025 s | 21.6 MiB | 342428 |
| PanJiaChen/vue-element-admin | typescript-javascript | medium | medium | 10502 | 0.014 s | 18.1 MiB | 757818 |
| kiwiirc/kiwiirc | typescript-javascript | medium | medium | 15135 | 0.016 s | 21.6 MiB | 935857 |
| bailicangdu/vue2-elm | typescript-javascript | small | small | 4236 | 0.070 s | 30.0 MiB | 60219 |
| docmirror/dev-sidecar | typescript-javascript | small | small | 8324 | 0.011 s | 20.2 MiB | 765851 |
| JakHuang/form-generator | typescript-javascript | small | small | 4247 | 16.981 s | 376.7 MiB | 250 |
| zxwk1998/vue-admin-better | typescript-javascript | small | small | 8928 | 0.025 s | 27.3 MiB | 357056 |
| Moonvy/OpenPromptStudio | typescript-javascript | small | small | 2383 | 0.017 s | 13.7 MiB | 136911 |
| vueComponent/ant-design-vue-pro | typescript-javascript | medium | medium | 11135 | 0.027 s | 17.6 MiB | 415140 |
| getgridea/gridea | typescript-javascript | small | small | 6670 | 0.011 s | 16.9 MiB | 608878 |
| woai3c/visual-drag-demo | typescript-javascript | small | small | 4345 | 0.017 s | 15.0 MiB | 260256 |
| GavinZhuLei/vue-form-making | typescript-javascript | small | small | 3404 | 3.412 s | 419.3 MiB | 998 |
| HoshinoSuzumi/CTFever | typescript-javascript | small | small | 6228 | 0.064 s | 20.3 MiB | 97547 |
| lensh/vue-qq | typescript-javascript | small | small | 4027 | 0.033 s | 19.5 MiB | 123724 |
| elunez/eladmin-web | typescript-javascript | medium | medium | 10603 | 0.018 s | 18.7 MiB | 578080 |
| pearmini/colorfu | typescript-javascript | small | small | 3522 | 0.023 s | 13.2 MiB | 154308 |
| ymm-tech/gods-pen | typescript-javascript | medium | medium | 13203 | 1.862 s | 119.1 MiB | 7089 |
| zhengguorong/h5maker | typescript-javascript | small | small | 3131 | 0.031 s | 15.9 MiB | 99788 |
| iamdarcy/hioshop-admin | typescript-javascript | small | small | 6463 | 0.026 s | 15.6 MiB | 247367 |
| herozhou/vue-framework-wz | typescript-javascript | medium | medium | 14092 | 0.142 s | 62.4 MiB | 99316 |
| myliang/fish-ui | typescript-javascript | small | small | 5665 | 0.139 s | 59.3 MiB | 40811 |
| umicro/uView | typescript-javascript | medium | medium | 23352 | 0.020 s | 29.6 MiB | 1184769 |
| wdlhao/vue2-element-touzi-admin | typescript-javascript | small | small | 4409 | 0.009 s | 15.2 MiB | 484270 |
| alaboshu/alaweb | typescript-javascript | medium | medium | 14009 | 0.019 s | 23.5 MiB | 729420 |
| Simon-He95/markstream-vue | typescript-javascript | large | large | 170014 | 0.170 s | 148.5 MiB | 1002618 |
| chiflix/splayerx | typescript-javascript | medium | medium | 44152 | 0.048 s | 46.9 MiB | 913498 |
| KlausSchaefers/quant-ux | typescript-javascript | large | large | 128113 | 0.079 s | 100.0 MiB | 1629644 |
| xiaozhu188/electron-vue-cloud-music | typescript-javascript | medium | medium | 13150 | 0.017 s | 19.8 MiB | 793944 |
| mainsail-crew/mainsail | typescript-javascript | medium | medium | 38999 | 0.048 s | 42.4 MiB | 815298 |
| tuandm/laravue | typescript-javascript | medium | medium | 11048 | 2.570 s | 75.0 MiB | 4299 |
| hua1995116/musiccloudWebapp | typescript-javascript | medium | medium | 17066 | 0.040 s | 39.2 MiB | 425153 |
| vform666/variant-form | typescript-javascript | medium | medium | 12380 | 0.026 s | 19.7 MiB | 472036 |
| Exrick/xboot-front | typescript-javascript | medium | medium | 21661 | 0.024 s | 22.4 MiB | 885353 |
| webmobiledev/vue-tradingview | typescript-javascript | medium | medium | 35288 | 0.933 s | 551.0 MiB | 37802 |
| fluidd-core/fluidd | typescript-javascript | medium | medium | 39279 | 0.031 s | 33.7 MiB | 1280562 |
| a54552239/pearProject | typescript-javascript | medium | medium | 12308 | 0.015 s | 21.2 MiB | 831287 |
| umicro/uView2.0 | typescript-javascript | medium | medium | 20293 | 0.020 s | 24.2 MiB | 991783 |
| stavyan/TinyShop-UniApp | typescript-javascript | medium | medium | 22036 | 1.446 s | 115.3 MiB | 15243 |
| N3-components/N3-components | typescript-javascript | large | large | 179301 | 1.465 s | 271.5 MiB | 122404 |
| gongfuxiang/shopxo-uniapp | typescript-javascript | large | large | 180390 | 2.646 s | 305.1 MiB | 68171 |
| gooking/uni-app-mall | typescript-javascript | large | large | 154319 | 0.412 s | 200.4 MiB | 374181 |
| dcloudio/uni-admin | typescript-javascript | large | large | 67902 | 3.610 s | 209.0 MiB | 18807 |
| HolodexNet/Holodex | typescript-javascript | medium | medium | 21867 | 0.029 s | 28.5 MiB | 744830 |
| FXLP/MarkTool | typescript-javascript | medium | medium | 17996 | 0.042 s | 25.0 MiB | 430005 |
| ITmonkey-cn/shopro-uniapp | typescript-javascript | medium | medium | 26214 | 0.056 s | 26.5 MiB | 467209 |
| auto-i18n/auto-i18n-translation-plugins | typescript-javascript | medium | medium | 11593 | 0.024 s | 18.5 MiB | 488657 |
| MegEngine/MegSpot | typescript-javascript | medium | medium | 15026 | 0.155 s | 48.5 MiB | 97015 |
| Akryum/guijs | typescript-javascript | medium | medium | 22392 | 0.091 s | 29.8 MiB | 245179 |
| SNFocus/approvalFlow | typescript-javascript | medium | medium | 20168 | 0.023 s | 23.2 MiB | 876735 |
| ClickerMonkey/dayspan-vuetify | typescript-javascript | medium | medium | 10090 | 0.099 s | 28.9 MiB | 101756 |
| Tucsky/aggr | typescript-javascript | medium | medium | 33619 | 0.032 s | 32.8 MiB | 1057196 |
| galaxy-s10/billd-desk | typescript-javascript | small | small | 9987 | 0.043 s | 19.5 MiB | 231065 |
| zouzhibin/zb-admin | typescript-javascript | medium | medium | 12797 | 0.058 s | 20.8 MiB | 219860 |
| CorentinTh/it-tools | typescript-javascript | small | small | 9618 | 0.035 s | 19.2 MiB | 278433 |
| readpage/undraw-ui | typescript-javascript | small | small | 8180 | 0.030 s | 17.2 MiB | 268210 |
| jiangrui1994/CloudSaver | typescript-javascript | small | small | 4181 | 0.031 s | 16.0 MiB | 133099 |
| dromara/go-view | typescript-javascript | medium | medium | 22485 | 0.118 s | 24.9 MiB | 189977 |
| Hiram-Wong/zyfun | typescript-javascript | large | large | 144839 | 0.293 s | 187.0 MiB | 493786 |
| quasarframework/quasar | typescript-javascript | large | large | 127459 | 0.233 s | 212.2 MiB | 547497 |
| snapshot-labs/snapshot-v1 | typescript-javascript | medium | medium | 28785 | 0.080 s | 26.3 MiB | 358325 |
| HalseySpicy/Geeker-Admin | typescript-javascript | small | small | 8691 | 0.031 s | 17.8 MiB | 277999 |
| youzan/vant | typescript-javascript | medium | medium | 41040 | 0.075 s | 39.6 MiB | 550860 |
| thinkgem/jeesite | typescript-javascript | medium | medium | 49070 | 0.170 s | 54.8 MiB | 288810 |
| FreeTubeApp/FreeTube | typescript-javascript | medium | medium | 34861 | 0.045 s | 33.0 MiB | 766321 |
| romainsimon/uisfx | typescript-javascript | small | small | 4665 | 0.015 s | 19.3 MiB | 311614 |
| vueuse/vueuse | typescript-javascript | medium | medium | 26071 | 0.141 s | 47.8 MiB | 185470 |
| HuLaSpark/HuLa | typescript-javascript | large | large | 51321 | 26.420 s | 264.9 MiB | 1943 |
| antfu-collective/icones | typescript-javascript | small | small | 6920 | 0.029 s | 17.2 MiB | 235361 |
| AutomaApp/automa | typescript-javascript | medium | medium | 38088 | 0.049 s | 30.6 MiB | 772128 |
| BaudDance/SerialAssistant | typescript-javascript | medium | medium | 10174 | 0.017 s | 22.1 MiB | 589480 |
| MoeKoeMusic/MoeKoeMusic | typescript-javascript | medium | medium | 18113 | 0.052 s | 24.8 MiB | 350376 |
| lin-xin/vue-manage-system | typescript-javascript | small | small | 2946 | 0.009 s | 14.5 MiB | 311122 |
| VueTorrent/VueTorrent | typescript-javascript | medium | medium | 16927 | 0.024 s | 24.3 MiB | 706860 |
| yangzongzhuan/RuoYi-Vue3 | typescript-javascript | medium | medium | 11407 | 0.014 s | 20.6 MiB | 822907 |
| lkw199711/smanga | typescript-javascript | medium | medium | 25185 | 0.128 s | 30.5 MiB | 196642 |
| Datlyfe/jira_clone | typescript-javascript | small | small | 4442 | 0.010 s | 16.2 MiB | 446662 |
| jd-opensource/nutui | typescript-javascript | medium | medium | 49371 | 0.192 s | 51.9 MiB | 256599 |
| newbee-ltd/newbee-mall-vue3-app | typescript-javascript | small | small | 5520 | 0.038 s | 19.0 MiB | 143508 |
| elk-zone/elk | typescript-javascript | medium | medium | 14317 | 0.113 s | 20.5 MiB | 126269 |
| doocs/md | typescript-javascript | medium | medium | 49236 | 0.288 s | 51.6 MiB | 170946 |
| x007xyz/flycut | typescript-javascript | small | small | 5857 | 0.038 s | 17.6 MiB | 155914 |
| jekip/naive-ui-admin | typescript-javascript | medium | medium | 11000 | 0.058 s | 18.6 MiB | 189729 |
| macrozheng/mall-admin-web | typescript-javascript | medium | medium | 11927 | 0.633 s | 108.1 MiB | 18832 |
| zyronon/TypeWords | typescript-javascript | medium | medium | 29319 | 0.392 s | 84.7 MiB | 74864 |
| EKKOLearnAI/ekko-studio | typescript-javascript | large | large | 313235 | 0.214 s | 312.5 MiB | 1463995 |
| october-coder/api-check | typescript-javascript | small | small | 4317 | 0.050 s | 15.0 MiB | 86488 |
| homer-dashboard/homer | typescript-javascript | small | small | 5020 | 0.054 s | 15.0 MiB | 93644 |
| hslr-s/sun-panel | typescript-javascript | small | small | 8354 | 0.055 s | 23.1 MiB | 151128 |
| kaangiray26/geddit-app | typescript-javascript | small | small | 3543 | 0.041 s | 16.7 MiB | 85864 |
| varletjs/varlet | typescript-javascript | medium | medium | 41250 | 0.103 s | 46.1 MiB | 401459 |
| kinopio-club/kinopio-client | typescript-javascript | large | large | 54932 | 0.196 s | 55.2 MiB | 280132 |
| Hacker233/resume-design | typescript-javascript | large | large | 95396 | 0.074 s | 82.3 MiB | 1289564 |
| JosephusPaye/Keen-UI | typescript-javascript | large | large | 85062 | 1.298 s | 204.7 MiB | 65517 |
| yudaocode/yudao-ui-admin-vue3 | typescript-javascript | large | large | 244434 | 0.277 s | 162.6 MiB | 881924 |
| itq5/OpenClaw-Admin | typescript-javascript | large | large | 55828 | 0.029 s | 53.8 MiB | 1912248 |
| yenche123/liubai | typescript-javascript | large | large | 105213 | 0.080 s | 65.2 MiB | 1313951 |
| epicmaxco/vuestic-ui | typescript-javascript | large | large | 65906 | 0.093 s | 91.2 MiB | 709372 |
| arco-design/arco-design-vue | typescript-javascript | large | large | 123587 | 0.087 s | 102.8 MiB | 1427450 |
| Simon-He95/markstream-vue | typescript-javascript | large | large | 170014 | 0.134 s | 148.8 MiB | 1270698 |
| KunMoe/kun-galgame-forum | typescript-javascript | large | large | 58586 | 0.156 s | 190.7 MiB | 374713 |
| staniel359/muffon | typescript-javascript | large | large | 93925 | 0.211 s | 53.5 MiB | 444316 |

Largest repository: stablyai/orca with 3455327 Production lines, 4.302 s median wall time, and 2439.6 MiB peak RSS.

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
| [morluto/rea](https://github.com/morluto/rea) | `412f92736e09` | PASS (exit code 0) |
| [keystonejs/keystone](https://github.com/keystonejs/keystone) | `c34ec685c3af` | PASS (exit code 0) |
| [sc-forks/solidity-coverage](https://github.com/sc-forks/solidity-coverage) | `8e52fd7eae73` | PASS (exit code 0) |
| [aurora-opensource/streetscape.gl](https://github.com/aurora-opensource/streetscape.gl) | `befae1354ca8` | PASS (exit code 0) |
| [gitkraken/vscode-gitlens](https://github.com/gitkraken/vscode-gitlens) | `195975d423d9` | PASS (exit code 0) |
| [affaan-m/ECC](https://github.com/affaan-m/ECC) | `4adeee6732a1` | PASS (exit code 0) |
| [deepseek-ai/deepseek-harness](https://github.com/deepseek-ai/deepseek-harness) | `4b399c39a6d1` | PASS (exit code 0) |
| [cloudflare/computer](https://github.com/cloudflare/computer) | `46f8d4af3a5a` | PASS (exit code 0) |
| [swamp-club/swamp](https://github.com/swamp-club/swamp) | `2d6f287adbd3` | PASS (exit code 0) |
| [react/react](https://github.com/react/react) | `edae846a9a17` | PASS (exit code 0) |
| [cloudflare/moltworker](https://github.com/cloudflare/moltworker) | `7b00c1d72921` | PASS (exit code 0) |
| [haydenull/logseq-plugin-agenda](https://github.com/haydenull/logseq-plugin-agenda) | `7cffbeeab9e9` | PASS (exit code 0) |
| [anomalyco/opencode](https://github.com/anomalyco/opencode) | `7bfda96047ae` | PASS (exit code 0) |
| [guopenghui/obsidian-language-learner](https://github.com/guopenghui/obsidian-language-learner) | `eea07a3f4715` | PASS (exit code 0) |
| [vuejs/vue](https://github.com/vuejs/vue) | `9e8870794008` | PASS (exit code 0) |
| [open-slide/open-slide](https://github.com/open-slide/open-slide) | `30b9f7f93fbb` | PASS (exit code 0) |
| [joBr99/nspanel-lovelace-ui](https://github.com/joBr99/nspanel-lovelace-ui) | `0006c6a9e72e` | PASS (exit code 0) |
| [n8n-io/n8n](https://github.com/n8n-io/n8n) | `467bcd35b9a5` | PASS (exit code 0) |
| [evolus/pencil](https://github.com/evolus/pencil) | `3fc5856b6041` | PASS (exit code 0) |
| [lobehub/lobe-vidol](https://github.com/lobehub/lobe-vidol) | `fa50051cfeaf` | PASS (exit code 0) |
| [firecrawl/firecrawl](https://github.com/firecrawl/firecrawl) | `cb8e1c09106e` | PASS (exit code 0) |
| [oblador/react-native-animatable](https://github.com/oblador/react-native-animatable) | `dfd7413734eb` | PASS (exit code 0) |
| [appandflow/react-native-ease](https://github.com/appandflow/react-native-ease) | `edbbccd9b6dd` | PASS (exit code 0) |
| [DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail) | `ebd8654c2c62` | PASS (exit code 0) |
| [PierreBeucher/cloudypad](https://github.com/PierreBeucher/cloudypad) | `b5925952099a` | PASS (exit code 0) |
| [modem-dev/hunk](https://github.com/modem-dev/hunk) | `015d39bf325c` | PASS (exit code 0) |
| [microsoft/vscode](https://github.com/microsoft/vscode) | `e8b6d8b54673` | PASS (exit code 0) |
| [usekaneo/kaneo](https://github.com/usekaneo/kaneo) | `e46680d28a00` | PASS (exit code 0) |
| [blocktronics/moebius](https://github.com/blocktronics/moebius) | `1f624d62654d` | PASS (exit code 0) |
| [elie222/rakazo](https://github.com/elie222/rakazo) | `d1a0eb6d058e` | PASS (exit code 0) |
| [clash-verge-rev/clash-verge-rev](https://github.com/clash-verge-rev/clash-verge-rev) | `1daee71a9e10` | PASS (exit code 0) |
| [DevExpress/testcafe](https://github.com/DevExpress/testcafe) | `3e933c682f24` | PASS (exit code 0) |
| [webdriverio/webdriverio](https://github.com/webdriverio/webdriverio) | `f50ab796927b` | PASS (exit code 0) |
| [anthropics/claude-code](https://github.com/anthropics/claude-code) | `2287e8ceed6e` | PASS (exit code 0) |
| [mattdelacdev/WOW](https://github.com/mattdelacdev/WOW) | `c248bd26104b` | PASS (exit code 0) |
| [PicGo/PicGo-Core](https://github.com/PicGo/PicGo-Core) | `9193ec072f07` | PASS (exit code 0) |
| [hiteshchoudhary/apihub](https://github.com/hiteshchoudhary/apihub) | `3163bf09d9ee` | PASS (exit code 0) |
| [swimlane/ngx-graph](https://github.com/swimlane/ngx-graph) | `39b2a8405d71` | PASS (exit code 0) |
| [iptv-org/iptv](https://github.com/iptv-org/iptv) | `8ff1c0aa6acc` | PASS (exit code 0) |
| [kody-hq/kody](https://github.com/kody-hq/kody) | `f6914a6f5a5d` | PASS (exit code 0) |
| [vercel/next.js](https://github.com/vercel/next.js) | `0173455ce606` | PASS (exit code 0) |
| [sghall/resonance](https://github.com/sghall/resonance) | `987eba30c99c` | PASS (exit code 0) |
| [jae-jae/Camtd](https://github.com/jae-jae/Camtd) | `23bb622a686d` | PASS (exit code 0) |
| [garrytan/gstack](https://github.com/garrytan/gstack) | `306ff23b9d2b` | PASS (exit code 0) |
| [stablyai/orca](https://github.com/stablyai/orca) | `d456987d232c` | PASS (exit code 0) |
| [reactjs/zh-hans.react.dev](https://github.com/reactjs/zh-hans.react.dev) | `4474b5d1e015` | PASS (exit code 0) |
| [excalidraw/excalidraw](https://github.com/excalidraw/excalidraw) | `dabd83c4aa6b` | PASS (exit code 0) |
| [anvaka/city-roads](https://github.com/anvaka/city-roads) | `a665d3977796` | PASS (exit code 0) |
| [LING71671/Open-ClaudeCode](https://github.com/LING71671/Open-ClaudeCode) | `1f0fab6b70c9` | PASS (exit code 0) |
| [shadcn-ui/ui](https://github.com/shadcn-ui/ui) | `0e5b2e621a9e` | PASS (exit code 0) |
| [Denrox/nestjs-microservices-example](https://github.com/Denrox/nestjs-microservices-example) | `112c1d352157` | PASS (exit code 0) |
| [earendil-works/pi](https://github.com/earendil-works/pi) | `129c326a4b63` | PASS (exit code 0) |
| [nodejs/node](https://github.com/nodejs/node) | `eaf46fc7a994` | PASS (exit code 0) |
| [purifycss/purifycss](https://github.com/purifycss/purifycss) | `be52c1c6b1b6` | PASS (exit code 0) |
| [seo-skills/seo-audit-skill](https://github.com/seo-skills/seo-audit-skill) | `f43ba12d6589` | PASS (exit code 0) |
| [TauricResearch/TradingAgents](https://github.com/TauricResearch/TradingAgents) | `121265d18d46` | PASS (exit code 0) |
| [a-ghorbani/pocketpal-ai](https://github.com/a-ghorbani/pocketpal-ai) | `25b1c1c495c8` | PASS (exit code 0) |
| [Leonxlnx/taste-skill](https://github.com/Leonxlnx/taste-skill) | `952435f63ace` | PASS (exit code 0) |
| [ChrisAbdo/MotionVariants](https://github.com/ChrisAbdo/MotionVariants) | `aca142d6027f` | PASS (exit code 0) |
| [addyosmani/agent-skills](https://github.com/addyosmani/agent-skills) | `e997ac5b9a74` | PASS (exit code 0) |
| [codebymitch/TitanBot](https://github.com/codebymitch/TitanBot) | `c59378a52a66` | PASS (exit code 0) |
| [DataV-Team/DataV-React](https://github.com/DataV-Team/DataV-React) | `423998d8ebe6` | PASS (exit code 0) |
| [yang991178/fluent-reader](https://github.com/yang991178/fluent-reader) | `591207030975` | PASS (exit code 0) |
| [mulaRahul/keyviz](https://github.com/mulaRahul/keyviz) | `a2be40778aa3` | PASS (exit code 0) |
| [shahabyazdi/react-multi-date-picker](https://github.com/shahabyazdi/react-multi-date-picker) | `ad739ff1a5e3` | PASS (exit code 0) |
| [Netflix-Skunkworks/sketchy](https://github.com/Netflix-Skunkworks/sketchy) | `24909d660955` | PASS (exit code 0) |
| [star-history/star-history](https://github.com/star-history/star-history) | `8f5608175d95` | PASS (exit code 0) |
| [bevacqua/react-dragula](https://github.com/bevacqua/react-dragula) | `25c363ce48f9` | PASS (exit code 0) |
| [axios/axios](https://github.com/axios/axios) | `71c87d506567` | PASS (exit code 0) |
| [sindresorhus/ora](https://github.com/sindresorhus/ora) | `413994cb92cc` | PASS (exit code 0) |
| [modelcontextprotocol/modelcontextprotocol](https://github.com/modelcontextprotocol/modelcontextprotocol) | `024d5255eb44` | PASS (exit code 0) |
| [jenissimo/unfake.js](https://github.com/jenissimo/unfake.js) | `663686899e83` | PASS (exit code 0) |
| [zuiidea/antd-admin](https://github.com/zuiidea/antd-admin) | `4dc473ba5563` | PASS (exit code 0) |
| [dreamhunter2333/chatgpt-tarot-divination](https://github.com/dreamhunter2333/chatgpt-tarot-divination) | `44d185187d1b` | PASS (exit code 0) |
| [GoogleCloudPlatform/knowledge-catalog](https://github.com/GoogleCloudPlatform/knowledge-catalog) | `c7947f60eb8a` | PASS (exit code 0) |
| [runtipi/runtipi](https://github.com/runtipi/runtipi) | `881559aebc74` | PASS (exit code 0) |
| [OpenCut-app/OpenCut](https://github.com/OpenCut-app/OpenCut) | `e66801077856` | PASS (exit code 0) |
| [bpmn-io/bpmn-js](https://github.com/bpmn-io/bpmn-js) | `3327bcf5c823` | PASS (exit code 0) |
| [Raathigesh/fabulous](https://github.com/Raathigesh/fabulous) | `10d55a87af42` | PASS (exit code 0) |
| [sinonjs/sinon](https://github.com/sinonjs/sinon) | `617dadd2004a` | PASS (exit code 0) |
| [tailwindlabs/tailwindcss](https://github.com/tailwindlabs/tailwindcss) | `f95406ebb8d9` | PASS (exit code 0) |
| [githubdulong/Script](https://github.com/githubdulong/Script) | `edce72c33d86` | PASS (exit code 0) |
| [voidcosmos/npkill](https://github.com/voidcosmos/npkill) | `ca908483869c` | PASS (exit code 0) |
| [puppeteer/puppeteer](https://github.com/puppeteer/puppeteer) | `d1ab44e96472` | PASS (exit code 0) |
| [louislam/uptime-kuma](https://github.com/louislam/uptime-kuma) | `dcc55dcbd7ed` | PASS (exit code 0) |
| [microsoft/fast](https://github.com/microsoft/fast) | `544a7306c5a5` | PASS (exit code 0) |
| [nexu-io/codex-slides](https://github.com/nexu-io/codex-slides) | `dbc2a5992e93` | PASS (exit code 0) |
| [zulip/zulip-desktop](https://github.com/zulip/zulip-desktop) | `4a5471e96704` | PASS (exit code 0) |
| [Egonex-AI/Understand-Anything](https://github.com/Egonex-AI/Understand-Anything) | `b232f3564462` | PASS (exit code 0) |
| [adamwdraper/Numeral-js](https://github.com/adamwdraper/Numeral-js) | `7de892ffb438` | PASS (exit code 0) |
| [modelcontextprotocol/servers](https://github.com/modelcontextprotocol/servers) | `c799c8552b0f` | PASS (exit code 0) |
| [margelo/react-native-vision-camera](https://github.com/margelo/react-native-vision-camera) | `d54fc486c3a9` | PASS (exit code 0) |
| [ChatGPTNextWeb/NextChat](https://github.com/ChatGPTNextWeb/NextChat) | `1d3dc3315129` | PASS (exit code 0) |
| [taskforcesh/bullmq](https://github.com/taskforcesh/bullmq) | `fd7bf342e852` | PASS (exit code 0) |
| [pastelsky/bundlephobia](https://github.com/pastelsky/bundlephobia) | `7dd02d00611b` | PASS (exit code 0) |
| [unicity-sphere/sphere](https://github.com/unicity-sphere/sphere) | `78e8589eb3ee` | PASS (exit code 0) |
| [ntegrals/openbrowser](https://github.com/ntegrals/openbrowser) | `067fc45d649b` | PASS (exit code 0) |
| [ruanyf/webpack-demos](https://github.com/ruanyf/webpack-demos) | `3a4da6852c82` | PASS (exit code 0) |
| [Fission-AI/OpenSpec](https://github.com/Fission-AI/OpenSpec) | `f1cd852f4edc` | PASS (exit code 0) |
| [Eugeny/tabby](https://github.com/Eugeny/tabby) | `dc72f059410a` | PASS (exit code 0) |
| [ultraworkers/claw-code](https://github.com/ultraworkers/claw-code) | `52bbfccb2a15` | PASS (exit code 0) |
| [SeaQL/sea-orm](https://github.com/SeaQL/sea-orm) | `c453c64eb0a5` | PASS (exit code 0) |
| [farion1231/cc-switch](https://github.com/farion1231/cc-switch) | `1963028ee162` | PASS (exit code 0) |
| [chenxiaolong/avbroot](https://github.com/chenxiaolong/avbroot) | `7dfb91140251` | PASS (exit code 0) |
| [openai/codex](https://github.com/openai/codex) | `c7005a3d84c3` | PASS (exit code 0) |
| [pkgxdev/pkgx](https://github.com/pkgxdev/pkgx) | `e927f6e0f81e` | PASS (exit code 0) |
| [rustdesk/rustdesk](https://github.com/rustdesk/rustdesk) | `45e34a69239c` | PASS (exit code 0) |
| [funstory-ai/BabelDOC](https://github.com/funstory-ai/BabelDOC) | `dd9adc352b95` | PASS (exit code 0) |
| [lanyeeee/copymanga-downloader](https://github.com/lanyeeee/copymanga-downloader) | `9de207a90f91` | PASS (exit code 0) |
| [ki-editor/ki-editor](https://github.com/ki-editor/ki-editor) | `9c898ed4b5b1` | PASS (exit code 0) |
| [pbakaus/impeccable](https://github.com/pbakaus/impeccable) | `2fc5e1459efb` | PASS (exit code 0) |
| [H-M-H/Weylus](https://github.com/H-M-H/Weylus) | `38a01a8f8e42` | PASS (exit code 0) |
| [estuary/flow](https://github.com/estuary/flow) | `02935502ee4d` | PASS (exit code 0) |
| [tauri-apps/tauri](https://github.com/tauri-apps/tauri) | `ffe0b2167c95` | PASS (exit code 0) |
| [messense/jieba-rs](https://github.com/messense/jieba-rs) | `bac49e65b86f` | PASS (exit code 0) |
| [jely2002/youtube-dl-gui](https://github.com/jely2002/youtube-dl-gui) | `c402ee39c0ea` | PASS (exit code 0) |
| [matthiaskrgr/cargo-cache](https://github.com/matthiaskrgr/cargo-cache) | `2f4497beeab9` | PASS (exit code 0) |
| [lune-org/lune](https://github.com/lune-org/lune) | `0ea48037a3aa` | PASS (exit code 0) |
| [FyroxEngine/Fyrox](https://github.com/FyroxEngine/Fyrox) | `92b214a13cb7` | PASS (exit code 0) |
| [zed-industries/zed](https://github.com/zed-industries/zed) | `150c2aaeca87` | PASS (exit code 0) |
| [bottlerocket-os/bottlerocket](https://github.com/bottlerocket-os/bottlerocket) | `59b0684a0407` | PASS (exit code 0) |
| [astral-sh/uv](https://github.com/astral-sh/uv) | `9bf01bef71c7` | PASS (exit code 0) |
| [linebender/druid](https://github.com/linebender/druid) | `0f8b1195e4e0` | PASS (exit code 0) |
| [GaoSSR/best-claude-hud](https://github.com/GaoSSR/best-claude-hud) | `0dd174e30eaa` | PASS (exit code 0) |
| [rtk-ai/rtk](https://github.com/rtk-ai/rtk) | `97e68d5358aa` | PASS (exit code 0) |
| [loco-rs/loco](https://github.com/loco-rs/loco) | `0fce092950d4` | PASS (exit code 0) |
| [unionlabs/union](https://github.com/unionlabs/union) | `031785bb6dc6` | PASS (exit code 0) |
| [bbqsrc/cargo-ndk](https://github.com/bbqsrc/cargo-ndk) | `8cffdefbc9fc` | PASS (exit code 0) |
| [dani-garcia/vaultwarden](https://github.com/dani-garcia/vaultwarden) | `dbd7829ed140` | PASS (exit code 0) |
| [skymanbp/autoshade](https://github.com/skymanbp/autoshade) | `3e200af5e88b` | PASS (exit code 0) |
| [BurntSushi/ripgrep](https://github.com/BurntSushi/ripgrep) | `3e85c6c148fd` | PASS (exit code 0) |
| [humblepenguinn/envio](https://github.com/humblepenguinn/envio) | `c5e3463644cb` | PASS (exit code 0) |
| [ccfddl/ccf-deadlines](https://github.com/ccfddl/ccf-deadlines) | `9bc33889e2f4` | PASS (exit code 0) |
| [image-rs/imageproc](https://github.com/image-rs/imageproc) | `e825693df992` | PASS (exit code 0) |
| [openinterpreter/openinterpreter](https://github.com/openinterpreter/openinterpreter) | `520887a24c38` | PASS (exit code 0) |
| [qarmin/szyszka](https://github.com/qarmin/szyszka) | `cd1ed2cb375a` | PASS (exit code 0) |
| [alacritty/alacritty](https://github.com/alacritty/alacritty) | `791efff6d74c` | PASS (exit code 0) |
| [paradedb/paradedb](https://github.com/paradedb/paradedb) | `da0ea4461040` | PASS (exit code 0) |
| [winnow-rs/winnow](https://github.com/winnow-rs/winnow) | `4c5941702d96` | PASS (exit code 0) |
| [jpochyla/psst](https://github.com/jpochyla/psst) | `40024e23b3df` | PASS (exit code 0) |
| [k06a/macpow](https://github.com/k06a/macpow) | `696de22d87ac` | PASS (exit code 0) |
| [databendlabs/databend](https://github.com/databendlabs/databend) | `85d49ed98003` | PASS (exit code 0) |
| [apollographql/router](https://github.com/apollographql/router) | `110f7694b7d5` | PASS (exit code 0) |
| [tw93/Pake](https://github.com/tw93/Pake) | `fbba237182ed` | PASS (exit code 0) |
| [1Password/arboard](https://github.com/1Password/arboard) | `538073486463` | PASS (exit code 0) |
| [sharkdp/bat](https://github.com/sharkdp/bat) | `72505e4555dc` | PASS (exit code 0) |
| [omerbenamram/evtx](https://github.com/omerbenamram/evtx) | `5d0a82b7b5a8` | PASS (exit code 0) |
| [FuelLabs/sway](https://github.com/FuelLabs/sway) | `2ce2b31118ef` | PASS (exit code 0) |
| [actix/actix](https://github.com/actix/actix) | `4fed9792ae78` | PASS (exit code 0) |
| [torrentplayer/torrentplayer](https://github.com/torrentplayer/torrentplayer) | `a4533bc6a5df` | PASS (exit code 0) |
| [starship/starship](https://github.com/starship/starship) | `064b6f20752a` | PASS (exit code 0) |
| [storytold/effectcraft](https://github.com/storytold/effectcraft) | `bfe6878d6535` | PASS (exit code 0) |
| [superradcompany/microsandbox](https://github.com/superradcompany/microsandbox) | `ab152d65e1c2` | PASS (exit code 0) |
| [wasm-bindgen/wasm-bindgen](https://github.com/wasm-bindgen/wasm-bindgen) | `c8ddc95c888c` | PASS (exit code 0) |
| [LLukas22/Jellyswarrm](https://github.com/LLukas22/Jellyswarrm) | `585f91637207` | PASS (exit code 0) |
| [typst/typst](https://github.com/typst/typst) | `1e62e68e9bdd` | PASS (exit code 0) |
| [kata-containers/kata-containers](https://github.com/kata-containers/kata-containers) | `620fcb59449b` | PASS (exit code 0) |
| [EpicGames/lore](https://github.com/EpicGames/lore) | `2219b7ef848c` | PASS (exit code 0) |
| [crocuda/pipelight](https://github.com/crocuda/pipelight) | `478d67baa8d1` | PASS (exit code 0) |
| [FuelLabs/fuel-core](https://github.com/FuelLabs/fuel-core) | `8bd82d4d1ff4` | PASS (exit code 0) |
| [spacejam/sled](https://github.com/spacejam/sled) | `e449d17111f4` | PASS (exit code 0) |
| [bytestring-net/bevy_lunex](https://github.com/bytestring-net/bevy_lunex) | `15fdc857d938` | PASS (exit code 0) |
| [Morganamilo/paru](https://github.com/Morganamilo/paru) | `df7d6d78318d` | PASS (exit code 0) |
| [yuxino/Mimi](https://github.com/yuxino/Mimi) | `f78b257f43c3` | PASS (exit code 0) |
| [vercel-labs/agent-browser](https://github.com/vercel-labs/agent-browser) | `3f43a2affd99` | PASS (exit code 0) |
| [pydantic/monty](https://github.com/pydantic/monty) | `a96e6bd72a0f` | PASS (exit code 0) |
| [mfontanini/presenterm](https://github.com/mfontanini/presenterm) | `aa667f91352e` | PASS (exit code 0) |
| [j178/prek](https://github.com/j178/prek) | `4ba8189c4c90` | PASS (exit code 0) |
| [rust-num/num-traits](https://github.com/rust-num/num-traits) | `1166177ec398` | PASS (exit code 0) |
| [clojure-rs/ClojureRS](https://github.com/clojure-rs/ClojureRS) | `cb64b4340954` | PASS (exit code 0) |
| [vi/websocat](https://github.com/vi/websocat) | `c8d9185087cf` | PASS (exit code 0) |
| [sharkdp/fd](https://github.com/sharkdp/fd) | `2e8648f10fe5` | PASS (exit code 0) |
| [crossbeam-rs/crossbeam](https://github.com/crossbeam-rs/crossbeam) | `81ff7fe69e8c` | PASS (exit code 0) |
| [tower-rs/tower-http](https://github.com/tower-rs/tower-http) | `8569ec8b99f6` | PASS (exit code 0) |
| [RustCrypto/AEADs](https://github.com/RustCrypto/AEADs) | `1ad331608610` | PASS (exit code 0) |
| [Leafwing-Studios/leafwing-input-manager](https://github.com/Leafwing-Studios/leafwing-input-manager) | `d07faab19380` | PASS (exit code 0) |
| [FuelLabs/fuels-rs](https://github.com/FuelLabs/fuels-rs) | `f5191b6aab3d` | PASS (exit code 0) |
| [Nazariglez/notan](https://github.com/Nazariglez/notan) | `385e22a730ad` | PASS (exit code 0) |
| [unicity-aos/aos-ce](https://github.com/unicity-aos/aos-ce) | `6e4e8ec147ea` | PASS (exit code 0) |
| [anza-xyz/pinocchio](https://github.com/anza-xyz/pinocchio) | `b45dd2a98e34` | PASS (exit code 0) |
| [pop-os/libcosmic](https://github.com/pop-os/libcosmic) | `009fb9d4138f` | PASS (exit code 0) |
| [neon-bindings/neon](https://github.com/neon-bindings/neon) | `452108e000b7` | PASS (exit code 0) |
| [RoaringBitmap/roaring-rs](https://github.com/RoaringBitmap/roaring-rs) | `fe8ac700d371` | PASS (exit code 0) |
| [Ruddle/Fomos](https://github.com/Ruddle/Fomos) | `336be2d5bb27` | PASS (exit code 0) |
| [fwdai/rowel](https://github.com/fwdai/rowel) | `f1363a8652fa` | PASS (exit code 0) |
| [cjpais/Handy](https://github.com/cjpais/Handy) | `792625e9c506` | PASS (exit code 0) |
| [cross-rs/cross](https://github.com/cross-rs/cross) | `a9301e91f72b` | PASS (exit code 0) |
| [pls-rs/pls](https://github.com/pls-rs/pls) | `26ce12ebbd8c` | PASS (exit code 0) |
| [AlexsJones/llmfit](https://github.com/AlexsJones/llmfit) | `3e7a8fc4215a` | PASS (exit code 0) |
| [zerobrewhq/zerobrew](https://github.com/zerobrewhq/zerobrew) | `cb288c08ccfd` | PASS (exit code 0) |
| [paperclip-rs/paperclip](https://github.com/paperclip-rs/paperclip) | `8d8f0c6b0772` | PASS (exit code 0) |
| [ck-zhang/reddix](https://github.com/ck-zhang/reddix) | `e2df2f48d583` | PASS (exit code 0) |
| [fujiapple852/trippy](https://github.com/fujiapple852/trippy) | `938605ba3462` | PASS (exit code 0) |
| [alloy-rs/core](https://github.com/alloy-rs/core) | `e81d93ccc17e` | PASS (exit code 0) |
| [napi-rs/napi-rs](https://github.com/napi-rs/napi-rs) | `fe23eb08a52e` | PASS (exit code 0) |
| [jeremychone/rust-genai](https://github.com/jeremychone/rust-genai) | `8faa1a4d5240` | PASS (exit code 0) |
| [tokio-rs/axum](https://github.com/tokio-rs/axum) | `8d8944e6db1a` | PASS (exit code 0) |
| [rust-lang/rustup](https://github.com/rust-lang/rustup) | `7747d0cd242b` | PASS (exit code 0) |
| [actix/actix-web](https://github.com/actix/actix-web) | `91254d42921c` | PASS (exit code 0) |
| [tokio-rs/tracing](https://github.com/tokio-rs/tracing) | `8d4d4d6ceaba` | PASS (exit code 0) |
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
| [pgmq/pgmq](https://github.com/pgmq/pgmq) | `51468f6ba2af` | PASS (exit code 0) |
| [oracle-samples/db-sample-schemas](https://github.com/oracle-samples/db-sample-schemas) | `6660bad68c07` | PASS (exit code 0) |
| [BrentOzarULTD/SQL-Server-First-Responder-Kit](https://github.com/BrentOzarULTD/SQL-Server-First-Responder-Kit) | `5d3a6811a44e` | PASS (exit code 0) |
| [olahallengren/sql-server-maintenance-solution](https://github.com/olahallengren/sql-server-maintenance-solution) | `41617578643e` | PASS (exit code 0) |
| [smpetersgithub/AdvancedSQLPuzzles](https://github.com/smpetersgithub/AdvancedSQLPuzzles) | `4fe0cac6e23f` | PASS (exit code 0) |
| [chinnonsantos/sql-paises-estados-cidades](https://github.com/chinnonsantos/sql-paises-estados-cidades) | `a705674ebf1e` | PASS (exit code 0) |
| [openmaptiles/openmaptiles](https://github.com/openmaptiles/openmaptiles) | `6c11838d3803` | PASS (exit code 0) |
| [pgpartman/pg_partman](https://github.com/pgpartman/pg_partman) | `e0a6c384a6c7` | PASS (exit code 0) |
| [lerocha/chinook-database](https://github.com/lerocha/chinook-database) | `7f67772503d7` | PASS (exit code 0) |
| [rin-nas/postgresql-patterns-library](https://github.com/rin-nas/postgresql-patterns-library) | `657ba2af7b08` | PASS (exit code 0) |
| [postgis/postgis](https://github.com/postgis/postgis) | `75af069142a6` | PASS (exit code 0) |
| [darold/pgFormatter](https://github.com/darold/pgFormatter) | `3aab449352e0` | PASS (exit code 0) |
| [NikolayS/PgQue](https://github.com/NikolayS/PgQue) | `c75cd8da5005` | PASS (exit code 0) |
| [tanelpoder/tpt-oracle](https://github.com/tanelpoder/tpt-oracle) | `45f0a4e15502` | PASS (exit code 0) |
| [erikdarlingdata/DarlingData](https://github.com/erikdarlingdata/DarlingData) | `bf5a0666c2b5` | PASS (exit code 0) |
| [NixOS/hydra](https://github.com/NixOS/hydra) | `e181b587af32` | PASS (exit code 0) |
| [amachanic/sp_whoisactive](https://github.com/amachanic/sp_whoisactive) | `40ac17b8e61a` | PASS (exit code 0) |
| [microsoft/fhir-server](https://github.com/microsoft/fhir-server) | `12673f5b31ab` | PASS (exit code 0) |
| [cahyadsn/wilayah](https://github.com/cahyadsn/wilayah) | `c2eff0881e3c` | PASS (exit code 0) |
| [utPLSQL/utPLSQL](https://github.com/utPLSQL/utPLSQL) | `01a89eae1b35` | PASS (exit code 0) |
| [NikolayS/postgres_dba](https://github.com/NikolayS/postgres_dba) | `d5c63fd11784` | PASS (exit code 0) |
| [trickerer/Trinity-Bots](https://github.com/trickerer/Trinity-Bots) | `a2a13b24d47b` | PASS (exit code 0) |
| [theory/pgtap](https://github.com/theory/pgtap) | `21ceed193bf3` | PASS (exit code 0) |
| [starkfell/100DaysOfIaC](https://github.com/starkfell/100DaysOfIaC) | `3b986fca6d53` | PASS (exit code 0) |
| [aquametalabs/aquameta](https://github.com/aquametalabs/aquameta) | `ec5dbe6b84ea` | PASS (exit code 0) |
| [jOOQ/sakila](https://github.com/jOOQ/sakila) | `e089a5b1ec9a` | PASS (exit code 0) |
| [microsoft/Windows-appsample-customers-orders-database](https://github.com/microsoft/Windows-appsample-customers-orders-database) | `247226c93728` | PASS (exit code 0) |
| [dbkangaroo/kangaroo](https://github.com/dbkangaroo/kangaroo) | `79018b4200ff` | PASS (exit code 0) |
| [mqttsnet/thinglinks](https://github.com/mqttsnet/thinglinks) | `3705ee1564fa` | PASS (exit code 0) |
| [marcingminski/sqlwatch](https://github.com/marcingminski/sqlwatch) | `7273c6cba78c` | PASS (exit code 0) |
| [lorint/AdventureWorks-for-Postgres](https://github.com/lorint/AdventureWorks-for-Postgres) | `b474991f0df1` | PASS (exit code 0) |
| [3dcitydb/3dcitydb](https://github.com/3dcitydb/3dcitydb) | `c2c3ab6609a9` | PASS (exit code 0) |
| [geocompass/pg-coordtransform](https://github.com/geocompass/pg-coordtransform) | `e5cf4ab0aea0` | PASS (exit code 0) |
| [tSQLt-org/tSQLt](https://github.com/tSQLt-org/tSQLt) | `4a921d0dacfb` | PASS (exit code 0) |
| [pljson/pljson](https://github.com/pljson/pljson) | `09a54e4e9318` | PASS (exit code 0) |
| [andrelugomes/digital-innovation-one](https://github.com/andrelugomes/digital-innovation-one) | `31982544848f` | PASS (exit code 0) |
| [Abstrct/Schemaverse](https://github.com/Abstrct/Schemaverse) | `47c01f886b21` | PASS (exit code 0) |
| [basedosdados/sdk](https://github.com/basedosdados/sdk) | `df859a6e71e2` | PASS (exit code 0) |
| [pgpointcloud/pointcloud](https://github.com/pgpointcloud/pointcloud) | `1770ff343183` | PASS (exit code 0) |
| [pgq/pgq](https://github.com/pgq/pgq) | `be3d2cee3fc7` | PASS (exit code 0) |
| [pgMemento/pgMemento](https://github.com/pgMemento/pgMemento) | `f09c44c96c55` | PASS (exit code 0) |
| [siqichen-usc/LeetCode-SQL-Summary](https://github.com/siqichen-usc/LeetCode-SQL-Summary) | `90114213c3ba` | PASS (exit code 0) |
| [bnagy/cgasm](https://github.com/bnagy/cgasm) | `6c54b38020a0` | PASS (exit code 0) |
| [postgis/h3-pg](https://github.com/postgis/h3-pg) | `f960a574eab6` | PASS (exit code 0) |
| [czwbig/Tmall_JavaEE](https://github.com/czwbig/Tmall_JavaEE) | `0a96527e8402` | PASS (exit code 0) |
| [Hameds/IranCountryDivisions](https://github.com/Hameds/IranCountryDivisions) | `37c01f5e776b` | PASS (exit code 0) |
| [powa-team/pg_qualstats](https://github.com/powa-team/pg_qualstats) | `ef98c7ec0613` | PASS (exit code 0) |
| [MontageD/nuxt-maopingshou](https://github.com/MontageD/nuxt-maopingshou) | `fe32517dc24c` | PASS (exit code 0) |
| [babelfish-for-postgresql/babelfish_extensions](https://github.com/babelfish-for-postgresql/babelfish_extensions) | `2a354b28e440` | PASS (exit code 0) |
| [xocolatl/periods](https://github.com/xocolatl/periods) | `b7bc4eac98d5` | PASS (exit code 0) |
| [DavidSchanzer/Sql-Server-DBA-Toolbox](https://github.com/DavidSchanzer/Sql-Server-DBA-Toolbox) | `64ff78e00dd8` | PASS (exit code 0) |
| [oraclebase/dba](https://github.com/oraclebase/dba) | `a3115408f679` | PASS (exit code 0) |
| [Dogkann/sql-calisma-ornekleri](https://github.com/Dogkann/sql-calisma-ornekleri) | `868734654821` | PASS (exit code 0) |
| [pgflow-dev/pgflow](https://github.com/pgflow-dev/pgflow) | `10b15f1641d1` | PASS (exit code 0) |
| [microsoft/Azure_Synapse_Toolbox](https://github.com/microsoft/Azure_Synapse_Toolbox) | `af39147d2449` | PASS (exit code 0) |
| [supabase/splinter](https://github.com/supabase/splinter) | `cc529aa9d3ee` | PASS (exit code 0) |
| [OHDSI/Vocabulary-v5.0](https://github.com/OHDSI/Vocabulary-v5.0) | `fd0ca46c1b41` | PASS (exit code 0) |
| [hasura/graphql-bench](https://github.com/hasura/graphql-bench) | `679efdc49e98` | PASS (exit code 0) |
| [pgspider/sqlite_fdw](https://github.com/pgspider/sqlite_fdw) | `ea52a24f63dd` | PASS (exit code 0) |
| [drobcosta/digital_innovation_one](https://github.com/drobcosta/digital_innovation_one) | `4692c08e41b6` | PASS (exit code 0) |
| [vibhorkum/pg_background](https://github.com/vibhorkum/pg_background) | `989b0b453a7c` | PASS (exit code 0) |
| [crtsh/certwatch_db](https://github.com/crtsh/certwatch_db) | `f4a6bc75510d` | PASS (exit code 0) |
| [NikolayS/pg_ash](https://github.com/NikolayS/pg_ash) | `fa121471316f` | PASS (exit code 0) |
| [ether-camp/ethereum-harmony](https://github.com/ether-camp/ethereum-harmony) | `3b9e8186f79d` | PASS (exit code 0) |
| [supabase-community/supabase-graphql-example](https://github.com/supabase-community/supabase-graphql-example) | `504560d3124a` | PASS (exit code 0) |
| [wuchong/flink-sql-demo](https://github.com/wuchong/flink-sql-demo) | `208f8902a10a` | PASS (exit code 0) |
| [TexanInParis/Effective-SQL](https://github.com/TexanInParis/Effective-SQL) | `8047973838c2` | PASS (exit code 0) |
| [pgspider/parquet_s3_fdw](https://github.com/pgspider/parquet_s3_fdw) | `cf4384dba7d1` | PASS (exit code 0) |
| [sivers/sivers](https://github.com/sivers/sivers) | `f7c6d2e0ec7a` | PASS (exit code 0) |
| [jeesun/oauthserver](https://github.com/jeesun/oauthserver) | `c4643ec3569f` | PASS (exit code 0) |
| [rrg92/sqlserver-lib](https://github.com/rrg92/sqlserver-lib) | `926096d87987` | PASS (exit code 0) |
| [cseagle/fREedom](https://github.com/cseagle/fREedom) | `49dda0d45799` | PASS (exit code 0) |
| [stac-utils/pgstac](https://github.com/stac-utils/pgstac) | `a2a214b64c82` | PASS (exit code 0) |
| [yudaocode/yudao-boot-mini](https://github.com/yudaocode/yudao-boot-mini) | `f03151e85edf` | PASS (exit code 0) |
| [orbisgis/h2gis](https://github.com/orbisgis/h2gis) | `c11ef1db28d7` | PASS (exit code 0) |
| [journeyapps/node-sqlcipher](https://github.com/journeyapps/node-sqlcipher) | `5240d730c9c9` | PASS (exit code 0) |
| [czwbig/Tmall_SSM](https://github.com/czwbig/Tmall_SSM) | `21e5b60451c4` | PASS (exit code 0) |
| [deajan/osync](https://github.com/deajan/osync) | `c3f77008b1ac` | PASS (exit code 0) |
| [ohmyzsh/ohmyzsh](https://github.com/ohmyzsh/ohmyzsh) | `abfce729ab56` | PASS (exit code 0) |
| [msitarzewski/agency-agents](https://github.com/msitarzewski/agency-agents) | `8ae6164602c9` | PASS (exit code 0) |
| [telekom-security/tpotce](https://github.com/telekom-security/tpotce) | `9c3ae4aea976` | PASS (exit code 0) |
| [nvm-sh/nvm](https://github.com/nvm-sh/nvm) | `3bf66860904e` | PASS (exit code 0) |
| [tw93/Mole](https://github.com/tw93/Mole) | `eaa95f99148e` | PASS (exit code 0) |
| [frankbria/ralph-claude-code](https://github.com/frankbria/ralph-claude-code) | `a487bc6136a3` | PASS (exit code 0) |
| [pi-hole/pi-hole](https://github.com/pi-hole/pi-hole) | `f7c0220e63e7` | PASS (exit code 0) |
| [getsentry/self-hosted](https://github.com/getsentry/self-hosted) | `835245951d60` | PASS (exit code 0) |
| [romkatv/powerlevel10k](https://github.com/romkatv/powerlevel10k) | `50a35cc8d9f1` | PASS (exit code 0) |
| [dockur/windows](https://github.com/dockur/windows) | `013ea27498e0` | PASS (exit code 0) |
| [Danilop95/Proxmox-Enhanced-Configuration-Utility](https://github.com/Danilop95/Proxmox-Enhanced-Configuration-Utility) | `d00fd0d1abae` | PASS (exit code 0) |
| [ublue-os/bazzite](https://github.com/ublue-os/bazzite) | `b42cdec64f91` | PASS (exit code 0) |
| [acmesh-official/acme.sh](https://github.com/acmesh-official/acme.sh) | `5567d7fe7298` | PASS (exit code 0) |
| [omacom/omarchy](https://github.com/omacom/omarchy) | `a11b6a601579` | PASS (exit code 0) |
| [testssl/testssl.sh](https://github.com/testssl/testssl.sh) | `f14f6610b86f` | PASS (exit code 0) |
| [kunchenguid/firstmate](https://github.com/kunchenguid/firstmate) | `b119e42294ce` | PASS (exit code 0) |
| [RROrg/rr](https://github.com/RROrg/rr) | `ccf322ff697f` | PASS (exit code 0) |
| [community-scripts/ProxmoxVE](https://github.com/community-scripts/ProxmoxVE) | `2a0ec4415f89` | PASS (exit code 0) |
| [conversun/fnos-apps](https://github.com/conversun/fnos-apps) | `071eaaee2f30` | PASS (exit code 0) |
| [233boy/v2ray](https://github.com/233boy/v2ray) | `707ecf7601ff` | PASS (exit code 0) |
| [hwdsl2/setup-ipsec-vpn](https://github.com/hwdsl2/setup-ipsec-vpn) | `3a5a4548b027` | PASS (exit code 0) |
| [xiaoyaDev/xiaoya-alist](https://github.com/xiaoyaDev/xiaoya-alist) | `dae54c1b2bcd` | PASS (exit code 0) |
| [OthmanAdi/planning-with-files](https://github.com/OthmanAdi/planning-with-files) | `189fd09fecb2` | PASS (exit code 0) |
| [mbadolato/iTerm2-Color-Schemes](https://github.com/mbadolato/iTerm2-Color-Schemes) | `39d0d4d40d14` | PASS (exit code 0) |
| [prasanthrangan/hyprdots](https://github.com/prasanthrangan/hyprdots) | `3c8b0dfb5e7f` | PASS (exit code 0) |
| [yuaotian/go-cursor-help](https://github.com/yuaotian/go-cursor-help) | `2d00ebc01eb9` | PASS (exit code 0) |
| [HariSekhon/DevOps-Bash-tools](https://github.com/HariSekhon/DevOps-Bash-tools) | `0ab20dad6852` | PASS (exit code 0) |
| [six2dez/reconftw](https://github.com/six2dez/reconftw) | `39252113a854` | PASS (exit code 0) |
| [zsh-users/zsh-syntax-highlighting](https://github.com/zsh-users/zsh-syntax-highlighting) | `e6683f20e5c3` | PASS (exit code 0) |
| [mack-a/v2ray-agent](https://github.com/mack-a/v2ray-agent) | `b5d76b921f82` | PASS (exit code 0) |
| [teddysun/shadowsocks_install](https://github.com/teddysun/shadowsocks_install) | `333637c337f3` | PASS (exit code 0) |
| [huifer/WellAlly-health](https://github.com/huifer/WellAlly-health) | `f604350c8448` | PASS (exit code 0) |
| [v1s1t0r1sh3r3/airgeddon](https://github.com/v1s1t0r1sh3r3/airgeddon) | `40c6beb3082a` | PASS (exit code 0) |
| [spaceship-prompt/spaceship-prompt](https://github.com/spaceship-prompt/spaceship-prompt) | `ef7f71da6307` | PASS (exit code 0) |
| [grahampugh/erase-install](https://github.com/grahampugh/erase-install) | `f5e2da3ba457` | PASS (exit code 0) |
| [pivpn/pivpn](https://github.com/pivpn/pivpn) | `aa96de7d27bf` | PASS (exit code 0) |
| [docker-mailserver/docker-mailserver](https://github.com/docker-mailserver/docker-mailserver) | `4f61137c1db0` | PASS (exit code 0) |
| [hex/claude-council](https://github.com/hex/claude-council) | `f2f7f42122b2` | PASS (exit code 0) |
| [linux-surface/linux-surface](https://github.com/linux-surface/linux-surface) | `3c4b467134a9` | PASS (exit code 0) |
| [kossakovsky/selfhost-ai](https://github.com/kossakovsky/selfhost-ai) | `c586bc70c841` | PASS (exit code 0) |
| [SuperManito/LinuxMirrors](https://github.com/SuperManito/LinuxMirrors) | `7f8989fd2373` | PASS (exit code 0) |
| [eylenburg/linoffice](https://github.com/eylenburg/linoffice) | `407cf61ef572` | PASS (exit code 0) |
| [termux/termux-packages](https://github.com/termux/termux-packages) | `0e3fd66f6eed` | PASS (exit code 0) |
| [attogram/bash-screensavers](https://github.com/attogram/bash-screensavers) | `b6bb74a24352` | PASS (exit code 0) |
| [ohmybash/oh-my-bash](https://github.com/ohmybash/oh-my-bash) | `94c2977eda06` | PASS (exit code 0) |
| [z-shell/zi](https://github.com/z-shell/zi) | `5d095f60bb45` | PASS (exit code 0) |
| [woniuzfb/aios](https://github.com/woniuzfb/aios) | `70b95081e851` | PASS (exit code 0) |
| [zplug/zplug](https://github.com/zplug/zplug) | `cc6906ea7ea1` | PASS (exit code 0) |
| [mishakorzik/AllHackingTools](https://github.com/mishakorzik/AllHackingTools) | `def693c66c49` | PASS (exit code 0) |
| [1N3/Sn1per](https://github.com/1N3/Sn1per) | `0e1cbf415566` | PASS (exit code 0) |
| [sorin-ionescu/prezto](https://github.com/sorin-ionescu/prezto) | `a7c61670c349` | PASS (exit code 0) |
| [kaldi-asr/kaldi](https://github.com/kaldi-asr/kaldi) | `e02e35f0254b` | PASS (exit code 0) |
| [Bash-it/bash-it](https://github.com/Bash-it/bash-it) | `0191fca5df3e` | PASS (exit code 0) |
| [shibco/ableton-linux](https://github.com/shibco/ableton-linux) | `1b1f596d17bb` | PASS (exit code 0) |
| [bin456789/reinstall](https://github.com/bin456789/reinstall) | `d9ede3db41dd` | PASS (exit code 0) |
| [juewuy/ShellCrash](https://github.com/juewuy/ShellCrash) | `34b768b5a5df` | PASS (exit code 0) |
| [google/oss-fuzz](https://github.com/google/oss-fuzz) | `3a14bf2b9776` | PASS (exit code 0) |
| [MariaDB/mariadb-docker](https://github.com/MariaDB/mariadb-docker) | `0d99c3d3d774` | PASS (exit code 0) |
| [Dicklesworthstone/claude_code_agent_farm](https://github.com/Dicklesworthstone/claude_code_agent_farm) | `d88ba78ea5e5` | PASS (exit code 0) |
| [wnlen/clash-for-linux](https://github.com/wnlen/clash-for-linux) | `42c26d8ad443` | PASS (exit code 0) |
| [RetroPie/RetroPie-Setup](https://github.com/RetroPie/RetroPie-Setup) | `427e76216633` | PASS (exit code 0) |
| [Gogh-Co/Gogh](https://github.com/Gogh-Co/Gogh) | `fd715c810bb0` | PASS (exit code 0) |
| [armbian/build](https://github.com/armbian/build) | `591920430bab` | PASS (exit code 0) |
| [ChrisTitusTech/linutil](https://github.com/ChrisTitusTech/linutil) | `c20db8be2c11` | PASS (exit code 0) |
| [Eric86777/vps-tcp-tune](https://github.com/Eric86777/vps-tcp-tune) | `6b5c9ae67420` | PASS (exit code 0) |
| [Aegrah/PANIX](https://github.com/Aegrah/PANIX) | `98e2e502e08b` | PASS (exit code 0) |
| [PeonPing/peon-ping](https://github.com/PeonPing/peon-ping) | `c9e8dadaede5` | PASS (exit code 0) |
| [akinomyoga/ble.sh](https://github.com/akinomyoga/ble.sh) | `152942758f56` | PASS (exit code 0) |
| [GameServerManagers/LinuxGSM](https://github.com/GameServerManagers/LinuxGSM) | `98be8a980846` | PASS (exit code 0) |
| [ToyoDAdoubi/doubi](https://github.com/ToyoDAdoubi/doubi) | `28184d72b855` | PASS (exit code 0) |
| [hestiacp/hestiacp](https://github.com/hestiacp/hestiacp) | `f1ae6b717d5f` | PASS (exit code 0) |
| [AryanVBW/LinuxDroid](https://github.com/AryanVBW/LinuxDroid) | `f7a10cfd69fc` | PASS (exit code 0) |
| [nyldn/claude-octopus](https://github.com/nyldn/claude-octopus) | `dfb3c173baa2` | PASS (exit code 0) |
| [sno-ai/sno-station-skills](https://github.com/sno-ai/sno-station-skills) | `531dad8d2619` | PASS (exit code 0) |
| [bitnami/containers](https://github.com/bitnami/containers) | `6a1ecf9482f8` | PASS (exit code 0) |
| [fluffypony/dothething](https://github.com/fluffypony/dothething) | `adfbcb51fa39` | PASS (exit code 0) |
| [jedi4ever/veewee](https://github.com/jedi4ever/veewee) | `0173803b6d9c` | PASS (exit code 0) |
| [leebaird/discover](https://github.com/leebaird/discover) | `82c20ee5072f` | PASS (exit code 0) |
| [BrowserBox/BrowserBox](https://github.com/BrowserBox/BrowserBox) | `bfe19bc86dcb` | PASS (exit code 0) |
| [e-m-b-a/emba](https://github.com/e-m-b-a/emba) | `c509f6651175` | PASS (exit code 0) |
| [pexoai/pexo-skills](https://github.com/pexoai/pexo-skills) | `f724267e45a0` | PASS (exit code 0) |
| [kejilion/sh](https://github.com/kejilion/sh) | `cd10a6be821a` | PASS (exit code 0) |
| [SamNet-dev/MTProxyMax](https://github.com/SamNet-dev/MTProxyMax) | `abb2a1db68fd` | PASS (exit code 0) |
| [scop/bash-completion](https://github.com/scop/bash-completion) | `db439a2c67ea` | PASS (exit code 0) |
| [replicatedhq/kURL](https://github.com/replicatedhq/kURL) | `757d1fb6d78f` | PASS (exit code 0) |
| [StressOzz/Zapret-Manager](https://github.com/StressOzz/Zapret-Manager) | `a0b855a2852b` | PASS (exit code 0) |
| [bioconda/bioconda-recipes](https://github.com/bioconda/bioconda-recipes) | `7a5d2bcb0c12` | PASS (exit code 0) |
| [centminmod/centminmod](https://github.com/centminmod/centminmod) | `4e7aec8585c6` | PASS (exit code 0) |
| [lavabit/robox](https://github.com/lavabit/robox) | `2b308999bda3` | PASS (exit code 0) |
| [Cloud-Wala-Banda/Labs-Solutions](https://github.com/Cloud-Wala-Banda/Labs-Solutions) | `74279e502b9f` | PASS (exit code 0) |
| [Dicklesworthstone/agentic_coding_flywheel_setup](https://github.com/Dicklesworthstone/agentic_coding_flywheel_setup) | `7c1967c83306` | PASS (exit code 0) |
| [zoddDev/dotfiles](https://github.com/zoddDev/dotfiles) | `01fa9923f5d8` | PASS (exit code 0) |
| [Gentleman-Programming/Gentleman.Dots](https://github.com/Gentleman-Programming/Gentleman.Dots) | `59aee785989c` | PASS (exit code 0) |
| [dragoonDorise/EmuDeck](https://github.com/dragoonDorise/EmuDeck) | `d181675eb9ab` | PASS (exit code 0) |
| [Chachamaru127/claude-code-harness](https://github.com/Chachamaru127/claude-code-harness) | `aeb665e8cc42` | PASS (exit code 0) |
| [linuxeye/lnmp](https://github.com/linuxeye/lnmp) | `3b4dff6ae362` | PASS (exit code 0) |
| [alexbelgium/hassio-addons](https://github.com/alexbelgium/hassio-addons) | `285495acb859` | PASS (exit code 0) |
| [matryer/xbar-plugins](https://github.com/matryer/xbar-plugins) | `44180ccde937` | PASS (exit code 0) |
| [oneinstack/oneinstack](https://github.com/oneinstack/oneinstack) | `fa0995bd466b` | PASS (exit code 0) |
| [keystonejs/keystone](https://github.com/keystonejs/keystone) | `c34ec685c3af` | PASS (exit code 0) |
| [open-slide/open-slide](https://github.com/open-slide/open-slide) | `30b9f7f93fbb` | PASS (exit code 0) |
| [usekaneo/kaneo](https://github.com/usekaneo/kaneo) | `e46680d28a00` | PASS (exit code 0) |
| [vercel/next.js](https://github.com/vercel/next.js) | `0173455ce606` | PASS (exit code 0) |
| [shadcn-ui/ui](https://github.com/shadcn-ui/ui) | `0e5b2e621a9e` | PASS (exit code 0) |
| [zuiidea/antd-admin](https://github.com/zuiidea/antd-admin) | `4dc473ba5563` | PASS (exit code 0) |
| [react/create-react-app](https://github.com/react/create-react-app) | `6254386531d2` | PASS (exit code 0) |
| [mui/material-ui](https://github.com/mui/material-ui) | `4ee439010d64` | PASS (exit code 0) |
| [margelo/react-native-vision-camera](https://github.com/margelo/react-native-vision-camera) | `d54fc486c3a9` | PASS (exit code 0) |
| [ChatGPTNextWeb/NextChat](https://github.com/ChatGPTNextWeb/NextChat) | `1d3dc3315129` | PASS (exit code 0) |
| [pmndrs/use-gesture](https://github.com/pmndrs/use-gesture) | `c779631aa059` | PASS (exit code 0) |
| [Ovyerus/prismaliser](https://github.com/Ovyerus/prismaliser) | `b08a906e6c19` | PASS (exit code 0) |
| [meta/docusaurus](https://github.com/meta/docusaurus) | `343097822317` | PASS (exit code 0) |
| [aws-amplify/amplify-js](https://github.com/aws-amplify/amplify-js) | `c08112f4b821` | PASS (exit code 0) |
| [makeplane/plane](https://github.com/makeplane/plane) | `723bb178f97b` | PASS (exit code 0) |
| [projectstorm/react-diagrams](https://github.com/projectstorm/react-diagrams) | `cd3bdd119376` | PASS (exit code 0) |
| [SyntaxUI/syntaxui](https://github.com/SyntaxUI/syntaxui) | `322491934c9e` | PASS (exit code 0) |
| [miurla/morphic](https://github.com/miurla/morphic) | `59e2be2445fe` | PASS (exit code 0) |
| [tldraw/signia](https://github.com/tldraw/signia) | `b55c1ec1349d` | PASS (exit code 0) |
| [tldraw/tldraw](https://github.com/tldraw/tldraw) | `9a831f6d9ebc` | PASS (exit code 0) |
| [maotoumao/MusicFreeDesktop](https://github.com/maotoumao/MusicFreeDesktop) | `f3b526a6c1ea` | PASS (exit code 0) |
| [ayastreb/money-tracker](https://github.com/ayastreb/money-tracker) | `4af70cff39f4` | PASS (exit code 0) |
| [TanStack/query](https://github.com/TanStack/query) | `635aad6a95b0` | PASS (exit code 0) |
| [webstudio-is/webstudio](https://github.com/webstudio-is/webstudio) | `726b288a3e20` | PASS (exit code 0) |
| [victoralvesf/aonsoku](https://github.com/victoralvesf/aonsoku) | `13343e35a7d5` | PASS (exit code 0) |
| [fireproof-storage/fireproof](https://github.com/fireproof-storage/fireproof) | `7de16b1da7d9` | PASS (exit code 0) |
| [benawad/dogehouse](https://github.com/benawad/dogehouse) | `584055ad407b` | PASS (exit code 0) |
| [reactive-resume/reactive-resume](https://github.com/reactive-resume/reactive-resume) | `88b337550eb5` | PASS (exit code 0) |
| [xitanggg/open-resume](https://github.com/xitanggg/open-resume) | `4f8255a2c763` | PASS (exit code 0) |
| [payloadcms/payload](https://github.com/payloadcms/payload) | `432a2541a4c1` | PASS (exit code 0) |
| [radix-ui/themes](https://github.com/radix-ui/themes) | `1faff10ac26a` | PASS (exit code 0) |
| [OnsenUI/OnsenUI](https://github.com/OnsenUI/OnsenUI) | `82c5ff8ce1b8` | PASS (exit code 0) |
| [AykutSarac/jsoncrack.com](https://github.com/AykutSarac/jsoncrack.com) | `c30e379df2c3` | PASS (exit code 0) |
| [uber/react-vis](https://github.com/uber/react-vis) | `92e2af2eac82` | PASS (exit code 0) |
| [code-forge-io/react-router-devtools](https://github.com/code-forge-io/react-router-devtools) | `025a4c24d545` | PASS (exit code 0) |
| [prevwong/craft.js](https://github.com/prevwong/craft.js) | `23f44f3208eb` | PASS (exit code 0) |
| [chvin/react-tetris](https://github.com/chvin/react-tetris) | `89435b72f127` | PASS (exit code 0) |
| [react-cosmos/react-cosmos](https://github.com/react-cosmos/react-cosmos) | `47332e1273a4` | PASS (exit code 0) |
| [stackworx/formik-mui](https://github.com/stackworx/formik-mui) | `d65e4627b30c` | PASS (exit code 0) |
| [xyflow/xyflow](https://github.com/xyflow/xyflow) | `9635a064f9d4` | PASS (exit code 0) |
| [Gamote/lottie-react](https://github.com/Gamote/lottie-react) | `4205a49678c9` | PASS (exit code 0) |
| [omeralpi/shadcn-phone-input](https://github.com/omeralpi/shadcn-phone-input) | `0ea744fe5285` | PASS (exit code 0) |
| [react-toolbox/react-toolbox](https://github.com/react-toolbox/react-toolbox) | `799da6783853` | PASS (exit code 0) |
| [garmeeh/next-seo](https://github.com/garmeeh/next-seo) | `738ef7e774ee` | PASS (exit code 0) |
| [mat-sz/filedrop](https://github.com/mat-sz/filedrop) | `257b00a842c5` | PASS (exit code 0) |
| [markdoc/markdoc](https://github.com/markdoc/markdoc) | `635fb7631b04` | PASS (exit code 0) |
| [LottieFiles/dotlottie-web](https://github.com/LottieFiles/dotlottie-web) | `db3f9b19e8e5` | PASS (exit code 0) |
| [appbaseio/dejavu](https://github.com/appbaseio/dejavu) | `8b8f11f40cd6` | PASS (exit code 0) |
| [stoatchat/for-legacy-web](https://github.com/stoatchat/for-legacy-web) | `8acff5232725` | PASS (exit code 0) |
| [jaredpalmer/formik](https://github.com/jaredpalmer/formik) | `91475adbf335` | PASS (exit code 0) |
| [PanJiaChen/vue-element-admin](https://github.com/PanJiaChen/vue-element-admin) | `6858a9ad6748` | PASS (exit code 0) |
| [kiwiirc/kiwiirc](https://github.com/kiwiirc/kiwiirc) | `7345960f0da2` | PASS (exit code 0) |
| [bailicangdu/vue2-elm](https://github.com/bailicangdu/vue2-elm) | `b85ff0220366` | PASS (exit code 0) |
| [docmirror/dev-sidecar](https://github.com/docmirror/dev-sidecar) | `bf1d8986ae18` | PASS (exit code 0) |
| [JakHuang/form-generator](https://github.com/JakHuang/form-generator) | `c4e20ad59a55` | PASS (exit code 0) |
| [zxwk1998/vue-admin-better](https://github.com/zxwk1998/vue-admin-better) | `b02834b2dd91` | PASS (exit code 0) |
| [Moonvy/OpenPromptStudio](https://github.com/Moonvy/OpenPromptStudio) | `707b6e5d3d02` | PASS (exit code 0) |
| [vueComponent/ant-design-vue-pro](https://github.com/vueComponent/ant-design-vue-pro) | `616df9e063a4` | PASS (exit code 0) |
| [getgridea/gridea](https://github.com/getgridea/gridea) | `48e4ab573bfa` | PASS (exit code 0) |
| [woai3c/visual-drag-demo](https://github.com/woai3c/visual-drag-demo) | `7b2f0b263527` | PASS (exit code 0) |
| [GavinZhuLei/vue-form-making](https://github.com/GavinZhuLei/vue-form-making) | `acec212b77b5` | PASS (exit code 0) |
| [HoshinoSuzumi/CTFever](https://github.com/HoshinoSuzumi/CTFever) | `3c1d26120a52` | PASS (exit code 0) |
| [lensh/vue-qq](https://github.com/lensh/vue-qq) | `5ad309829aaf` | PASS (exit code 0) |
| [elunez/eladmin-web](https://github.com/elunez/eladmin-web) | `6e20207bbaf9` | PASS (exit code 0) |
| [pearmini/colorfu](https://github.com/pearmini/colorfu) | `3ab8947e27c4` | PASS (exit code 0) |
| [ymm-tech/gods-pen](https://github.com/ymm-tech/gods-pen) | `c1c18ada8ff0` | PASS (exit code 0) |
| [zhengguorong/h5maker](https://github.com/zhengguorong/h5maker) | `d375d3a9862c` | PASS (exit code 0) |
| [iamdarcy/hioshop-admin](https://github.com/iamdarcy/hioshop-admin) | `4b181c5a6982` | PASS (exit code 0) |
| [herozhou/vue-framework-wz](https://github.com/herozhou/vue-framework-wz) | `c500d578ef81` | PASS (exit code 0) |
| [myliang/fish-ui](https://github.com/myliang/fish-ui) | `422559409192` | PASS (exit code 0) |
| [umicro/uView](https://github.com/umicro/uView) | `1c73d473e15d` | PASS (exit code 0) |
| [wdlhao/vue2-element-touzi-admin](https://github.com/wdlhao/vue2-element-touzi-admin) | `7a73cd93e5e3` | PASS (exit code 0) |
| [alaboshu/alaweb](https://github.com/alaboshu/alaweb) | `bbc6e616d538` | PASS (exit code 0) |
| [Simon-He95/markstream-vue](https://github.com/Simon-He95/markstream-vue) | `0d7d8cd446f3` | PASS (exit code 0) |
| [chiflix/splayerx](https://github.com/chiflix/splayerx) | `032efcc9924c` | PASS (exit code 0) |
| [KlausSchaefers/quant-ux](https://github.com/KlausSchaefers/quant-ux) | `661e29b216f2` | PASS (exit code 0) |
| [xiaozhu188/electron-vue-cloud-music](https://github.com/xiaozhu188/electron-vue-cloud-music) | `f911e765fd56` | PASS (exit code 0) |
| [mainsail-crew/mainsail](https://github.com/mainsail-crew/mainsail) | `ff70ceb3c49a` | PASS (exit code 0) |
| [tuandm/laravue](https://github.com/tuandm/laravue) | `b56ec7526e47` | PASS (exit code 0) |
| [hua1995116/musiccloudWebapp](https://github.com/hua1995116/musiccloudWebapp) | `3522f6c28610` | PASS (exit code 0) |
| [vform666/variant-form](https://github.com/vform666/variant-form) | `24e62c360bab` | PASS (exit code 0) |
| [Exrick/xboot-front](https://github.com/Exrick/xboot-front) | `fb933de4c592` | PASS (exit code 0) |
| [webmobiledev/vue-tradingview](https://github.com/webmobiledev/vue-tradingview) | `0c22802ad4b6` | PASS (exit code 0) |
| [fluidd-core/fluidd](https://github.com/fluidd-core/fluidd) | `0ffcd7f2ca66` | PASS (exit code 0) |
| [a54552239/pearProject](https://github.com/a54552239/pearProject) | `900c02bc8719` | PASS (exit code 0) |
| [umicro/uView2.0](https://github.com/umicro/uView2.0) | `e5649b708bb5` | PASS (exit code 0) |
| [stavyan/TinyShop-UniApp](https://github.com/stavyan/TinyShop-UniApp) | `c0ed622beb2b` | PASS (exit code 0) |
| [N3-components/N3-components](https://github.com/N3-components/N3-components) | `6c65c408a90c` | PASS (exit code 0) |
| [gongfuxiang/shopxo-uniapp](https://github.com/gongfuxiang/shopxo-uniapp) | `a3b04daeef9a` | PASS (exit code 0) |
| [gooking/uni-app-mall](https://github.com/gooking/uni-app-mall) | `56f3dcfda3c8` | PASS (exit code 0) |
| [dcloudio/uni-admin](https://github.com/dcloudio/uni-admin) | `2a865af27bce` | PASS (exit code 0) |
| [HolodexNet/Holodex](https://github.com/HolodexNet/Holodex) | `8c6d0dacbe93` | PASS (exit code 0) |
| [FXLP/MarkTool](https://github.com/FXLP/MarkTool) | `0d2f77de4d40` | PASS (exit code 0) |
| [ITmonkey-cn/shopro-uniapp](https://github.com/ITmonkey-cn/shopro-uniapp) | `cc2ed389b9d7` | PASS (exit code 0) |
| [auto-i18n/auto-i18n-translation-plugins](https://github.com/auto-i18n/auto-i18n-translation-plugins) | `09cd872214d3` | PASS (exit code 0) |
| [MegEngine/MegSpot](https://github.com/MegEngine/MegSpot) | `2d0e05e116ad` | PASS (exit code 0) |
| [Akryum/guijs](https://github.com/Akryum/guijs) | `a3b0f92c4c3a` | PASS (exit code 0) |
| [SNFocus/approvalFlow](https://github.com/SNFocus/approvalFlow) | `1913b41941c1` | PASS (exit code 0) |
| [ClickerMonkey/dayspan-vuetify](https://github.com/ClickerMonkey/dayspan-vuetify) | `842c66a7cc3f` | PASS (exit code 0) |
| [Tucsky/aggr](https://github.com/Tucsky/aggr) | `41c1609ea3ac` | PASS (exit code 0) |
| [galaxy-s10/billd-desk](https://github.com/galaxy-s10/billd-desk) | `9212de860f0d` | PASS (exit code 0) |
| [zouzhibin/zb-admin](https://github.com/zouzhibin/zb-admin) | `10ac76648902` | PASS (exit code 0) |
| [CorentinTh/it-tools](https://github.com/CorentinTh/it-tools) | `d505845f918e` | PASS (exit code 0) |
| [readpage/undraw-ui](https://github.com/readpage/undraw-ui) | `f7fe6b657cf6` | PASS (exit code 0) |
| [jiangrui1994/CloudSaver](https://github.com/jiangrui1994/CloudSaver) | `672cc48ab656` | PASS (exit code 0) |
| [dromara/go-view](https://github.com/dromara/go-view) | `7d88704d9c18` | PASS (exit code 0) |
| [Hiram-Wong/zyfun](https://github.com/Hiram-Wong/zyfun) | `ffba0e2c8b72` | PASS (exit code 0) |
| [quasarframework/quasar](https://github.com/quasarframework/quasar) | `7de7b9f8fd64` | PASS (exit code 0) |
| [snapshot-labs/snapshot-v1](https://github.com/snapshot-labs/snapshot-v1) | `15f515c4e36d` | PASS (exit code 0) |
| [HalseySpicy/Geeker-Admin](https://github.com/HalseySpicy/Geeker-Admin) | `ad08fdd1c08b` | PASS (exit code 0) |
| [youzan/vant](https://github.com/youzan/vant) | `7cc499279866` | PASS (exit code 0) |
| [thinkgem/jeesite](https://github.com/thinkgem/jeesite) | `ba594847585c` | PASS (exit code 0) |
| [FreeTubeApp/FreeTube](https://github.com/FreeTubeApp/FreeTube) | `efa0915df12e` | PASS (exit code 0) |
| [romainsimon/uisfx](https://github.com/romainsimon/uisfx) | `9950fe66f993` | PASS (exit code 0) |
| [vueuse/vueuse](https://github.com/vueuse/vueuse) | `6680e578f149` | PASS (exit code 0) |
| [HuLaSpark/HuLa](https://github.com/HuLaSpark/HuLa) | `0ce2a98ddf29` | PASS (exit code 0) |
| [antfu-collective/icones](https://github.com/antfu-collective/icones) | `02fd287a36d4` | PASS (exit code 0) |
| [AutomaApp/automa](https://github.com/AutomaApp/automa) | `a4cbe34a60c9` | PASS (exit code 0) |
| [BaudDance/SerialAssistant](https://github.com/BaudDance/SerialAssistant) | `23892f4bd0af` | PASS (exit code 0) |
| [MoeKoeMusic/MoeKoeMusic](https://github.com/MoeKoeMusic/MoeKoeMusic) | `6be8e5c201ee` | PASS (exit code 0) |
| [lin-xin/vue-manage-system](https://github.com/lin-xin/vue-manage-system) | `6a7019ec1a74` | PASS (exit code 0) |
| [VueTorrent/VueTorrent](https://github.com/VueTorrent/VueTorrent) | `766974a709d5` | PASS (exit code 0) |
| [yangzongzhuan/RuoYi-Vue3](https://github.com/yangzongzhuan/RuoYi-Vue3) | `3c2b70c30ff9` | PASS (exit code 0) |
| [lkw199711/smanga](https://github.com/lkw199711/smanga) | `73acb54d124c` | PASS (exit code 0) |
| [Datlyfe/jira_clone](https://github.com/Datlyfe/jira_clone) | `72c7a35b3679` | PASS (exit code 0) |
| [jd-opensource/nutui](https://github.com/jd-opensource/nutui) | `212c7c3af6d0` | PASS (exit code 0) |
| [newbee-ltd/newbee-mall-vue3-app](https://github.com/newbee-ltd/newbee-mall-vue3-app) | `07740cba11c2` | PASS (exit code 0) |
| [elk-zone/elk](https://github.com/elk-zone/elk) | `ff32c55e5f1f` | PASS (exit code 0) |
| [doocs/md](https://github.com/doocs/md) | `80b43d495bf5` | PASS (exit code 0) |
| [x007xyz/flycut](https://github.com/x007xyz/flycut) | `8071cf7c9969` | PASS (exit code 0) |
| [jekip/naive-ui-admin](https://github.com/jekip/naive-ui-admin) | `c9db4cde4472` | PASS (exit code 0) |
| [macrozheng/mall-admin-web](https://github.com/macrozheng/mall-admin-web) | `81fc17e5a19f` | PASS (exit code 0) |
| [zyronon/TypeWords](https://github.com/zyronon/TypeWords) | `1bcc2a2c0a16` | PASS (exit code 0) |
| [EKKOLearnAI/ekko-studio](https://github.com/EKKOLearnAI/ekko-studio) | `f57b784f7c52` | PASS (exit code 0) |
| [october-coder/api-check](https://github.com/october-coder/api-check) | `b075d293a640` | PASS (exit code 0) |
| [homer-dashboard/homer](https://github.com/homer-dashboard/homer) | `b3f7fd87813c` | PASS (exit code 0) |
| [hslr-s/sun-panel](https://github.com/hslr-s/sun-panel) | `59831cedac62` | PASS (exit code 0) |
| [kaangiray26/geddit-app](https://github.com/kaangiray26/geddit-app) | `7eb5cc2499b4` | PASS (exit code 0) |
| [varletjs/varlet](https://github.com/varletjs/varlet) | `4d85d1582917` | PASS (exit code 0) |
| [kinopio-club/kinopio-client](https://github.com/kinopio-club/kinopio-client) | `32f601038ad3` | PASS (exit code 0) |
| [Hacker233/resume-design](https://github.com/Hacker233/resume-design) | `b87a87f8d8e9` | PASS (exit code 0) |
| [JosephusPaye/Keen-UI](https://github.com/JosephusPaye/Keen-UI) | `3348200acb23` | PASS (exit code 0) |
| [yudaocode/yudao-ui-admin-vue3](https://github.com/yudaocode/yudao-ui-admin-vue3) | `af5d4870b70e` | PASS (exit code 0) |
| [itq5/OpenClaw-Admin](https://github.com/itq5/OpenClaw-Admin) | `d722891ec634` | PASS (exit code 0) |
| [yenche123/liubai](https://github.com/yenche123/liubai) | `3dab83a16d34` | PASS (exit code 0) |
| [epicmaxco/vuestic-ui](https://github.com/epicmaxco/vuestic-ui) | `c5337ed8e7e2` | PASS (exit code 0) |
| [arco-design/arco-design-vue](https://github.com/arco-design/arco-design-vue) | `f5f403eba18c` | PASS (exit code 0) |
| [Simon-He95/markstream-vue](https://github.com/Simon-He95/markstream-vue) | `0d7d8cd446f3` | PASS (exit code 0) |
| [KunMoe/kun-galgame-forum](https://github.com/KunMoe/kun-galgame-forum) | `80cb39157edc` | PASS (exit code 0) |
| [staniel359/muffon](https://github.com/staniel359/muffon) | `f4eebf9af69b` | PASS (exit code 0) |

## Audit sample

Each sample is deterministically stratified across participating languages and repositories with a per-repository cap, using a seed derived from the pinned commits.

Reviewer: agent. These are agent-reviewed false positive rates; a person can recheck every verdict in the verdicts file.

| Category | Sampled | Reviewed | False positives | False positive rate |
| --- | --- | --- | --- | --- |
| Source sets | 100 | 100 | 3 | 3.00% |
| Flagged lines | 100 | 100 | 15 | 15.00% |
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

Seed `450845187fcf2345`; 100 of 121311 Findings.

- `simolus3/drift sqlparser/lib/src/reader/tokenizer/token_source.dart:56 else-after-return`
- `aarzilli/nucular text.go:445 else-after-return`
- `matthiaskrgr/cargo-cache src/commands/query.rs:178 redundant-closure`
- `xonsh/xonsh xonsh/tools.py:2671 else-after-return`
- `sno-ai/sno-station-skills skills/J-peer-review-and-audit/peer-review/skill/scripts/run-adversarial-review.sh:1120 else-after-return`
- `rin-nas/postgresql-patterns-library DDL_log_to_table/do.4_views.sql:39 having-without-aggregate`
- `dingo/api src/Routing/Router.php:158 else-after-return`
- `gitkraken/vscode-gitlens scripts/contributions/whenParser.mts:1098 else-after-return`
- `chen08209/FlClash plugins/rust_api/lib/src/rust/frb_generated.dart:3899 else-after-return`
- `SpecterOps/AzureHound models/azure/function_app.go:48 else-after-return`
- `yuxino/Mimi shared/mimi-android-jni/src/runtime/contracts.rs:67 redundant-closure`
- `piglei/ai-vocabulary-builder voc_builder/infras/ai.py:140 else-after-return`
- `conversun/fnos-apps test/test-wizard.sh:22 else-after-return`
- `pgspider/parquet_s3_fdw sql/17.0/parquet_s3_fdw_post.sql:1231 having-without-aggregate`
- `firefly-iii/firefly-iii app/Services/Internal/Update/JournalUpdateService.php:773 ternary-yields-boolean`
- `shadcn-ui/ui apps/v4/registry/bases/aria/blocks/preview/cards/bar-visualizer.tsx:235 else-after-return`
- `avdept/JellyBoxPlayer packages/audio_session/lib/src/core.dart:291 else-after-return`
- `gruntwork-io/terragrunt pkg/config/config.go:1632 if-else-returns-boolean`
- `jeremychone/rust-genai src/adapter/adapters/anthropic/ant_model.rs:132 else-after-return`
- `harlanhong/CVPR2022-DaGAN face-alignment/face_alignment/api.py:266 else-after-return`
- `dockur/windows src/mido.sh:616 else-after-return`
- `darold/pgFormatter t/pg-test-files/sql/collate.icu.utf8.sql:882 having-without-aggregate`
- `phpDocumentor/TypeResolver tests/benchmark/Assets/mpdf.php:2212 else-after-return`
- `vuejs/vue packages/server-renderer/src/optimizing-compiler/modules.ts:86 else-after-return`
- `alibaba/fish-redux lib/src/redux/connector.dart:61 else-after-return`
- `router-for-me/CLIProxyAPI internal/api/handlers/management/auth_files.go:1102 if-else-returns-boolean`
- `crossbeam-rs/crossbeam crossbeam-channel/tests/select.rs:1520 else-after-return`
- `D4Vinci/Scrapling scrapling/engines/_browsers/_stealth.py:162 else-after-return`
- `kossakovsky/selfhost-ai scripts/05_configure_services.sh:158 else-after-return`
- `siqichen-usc/LeetCode-SQL-Summary Subquery/Simple-Subquery/614_Second_Degree_Follower.sql:4 having-without-aggregate`
- `coollabsio/coolify app/Actions/Server/InstallDocker.php:69 else-after-return`
- `appandflow/react-native-ease .yarn/releases/yarn-4.11.0.cjs:266 else-after-return`
- `roughike/inKino core/lib/src/redux/show/show_selectors.dart:28 else-after-return`
- `mark3labs/mcp-go mcp/headers.go:166 if-else-returns-boolean`
- `rtk-ai/rtk src/cmds/python/pytest_cmd.rs:144 else-after-return`
- `Kuaishou-OneRec/OpenOneRec verl_distillation/verl/utils/rendezvous/ray_backend.py:67 else-after-return`
- `1N3/Sn1per modes/flyover.sh:115 legacy-backticks`
- `babelfish-for-postgresql/babelfish_extensions contrib/babelfishpg_tsql/sql/ownership.sql:684 or-chain-collapses-to-in`
- `sebastianbergmann/php-code-coverage tests/_files/source_without_namespace.php:15 ternary-yields-boolean`
- `anvaka/city-roads src/createOverlayManager.js:115 else-after-return`
- `bp74/StageXL lib/src/text/text_field.dart:279 else-after-return`
- `NyaaPantsu/nyaa utils/validator/user/functions.go:18 if-else-returns-boolean`
- `bbqsrc/cargo-ndk src/cargo.rs:95 redundant-closure`
- `poljar/weechat-matrix matrix/colors.py:465 else-after-return`
- `Danilop95/Proxmox-Enhanced-Configuration-Utility src/proxmox-configurator.sh:867 else-after-return`
- `OHDSI/Vocabulary-v5.0 LPD_Australia/archive/load_stage.sql:975 or-chain-collapses-to-in`
- `dompdf/dompdf tests/OutputTest/OutputTest.php:202 else-after-return`
- `joBr99/nspanel-lovelace-ui ioBroker/NsPanelTs.ts:3649 else-after-return`
- `liuchuancong/pure_live_TV lib/platforms/douyu/douyu_danmaku.dart:255 else-after-return`
- `kubernetes-sigs/kubebuilder docs/book/utils/litgo/literate.go:143 if-else-returns-boolean`
- `jpochyla/psst psst-gui/src/webapi/local.rs:395 else-after-return`
- `HypothesisWorks/hypothesis hypothesis/src/hypothesis/control.py:384 else-after-return`
- `Dicklesworthstone/agentic_coding_flywheel_setup install.sh:3072 else-after-return`
- `pgspider/sqlite_fdw sql/14.12/extra/select_having.sql:66 having-without-aggregate`
- `opencart/opencart upload/system/library/cart/length.php:93 else-after-return`
- `evolus/pencil app/lib/widget/MapView.js:1816 if-else-returns-boolean`
- `felangel/bloc examples/flutter_todos/lib/todos_overview/view/todos_overview_page.dart:99 else-after-return`
- `alibaba/open-code-review internal/tool/code_search.go:287 if-else-returns-boolean`
- `vercel-labs/agent-browser cli/src/native/flow/hosts.rs:78 redundant-closure`
- `google-deepmind/sonnet sonnet/src/utils.py:253 else-after-return`
- `StressOzz/Zapret-Manager files/proxy_zms.sh:225 redundant-exit-status-check`
- `TexanInParis/Effective-SQL IBM DB2/Chapter 05/Listing 5.008.sql:10 having-without-aggregate`
- `bobthecow/psysh src/Configuration.php:2522 else-after-return`
- `Egonex-AI/Understand-Anything scripts/generate-large-graph.mjs:216 else-after-return`
- `appshubcc/Bettbox lib/common/media_unlock_checker.dart:315 else-after-return`
- `MHSanaei/3x-ui internal/web/service/tgbot/tgbot_router.go:963 else-after-return`
- `openai/codex codex-rs/tui/src/chatwidget/tests/exec_flow.rs:1674 redundant-closure`
- `FoundationAgents/MetaGPT metagpt/ext/aflow/scripts/optimizer_utils/experience_utils.py:80 else-after-return`
- `Chachamaru127/claude-code-harness scripts/auto-checkpoint.sh:108 else-after-return`
- `postgis/postgis regress/core/mvt.sql:374 or-chain-collapses-to-in`
- `digininja/DVWA vulnerabilities/captcha/source/low.php:33 else-after-return`
- `pastelsky/bundlephobia client/components/QuickStatsBar/QuickStatsBar.tsx:126 else-after-return`
- `appditto/natrium_wallet_flutter lib/model/wallet.dart:106 else-after-return`
- `gofiber/fiber req.go:631 if-else-returns-boolean`
- `typst/typst crates/typst-library/src/model/link.rs:394 else-after-return`
- `kennbroorg/iKy backend/modules/sherlock/sherlock_tasks.py:154 trailing-bare-return`
- `z-shell/zi lib/zsh/install.zsh:1003 else-after-return`
- `erikdarlingdata/DarlingData sp_PerfCheck/sp_PerfCheck.sql:2029 having-without-aggregate`
- `livewire/livewire src/Features/SupportPageComponents/SupportPageComponents.php:189 else-after-return`
- `deepseek-ai/deepseek-harness vendor/schemastery/src/index.ts:870 else-after-return`
- `gskinnerTeam/flutter-wonderous-app lib/ui/common/controls/buttons.dart:82 else-after-return`
- `docker/compose cmd/compose/compose.go:244 else-after-return`
- `pkgxdev/pkgx crates/lib/src/utils.rs:15 else-after-return`
- `pymc-devs/pymc pymc/gp/cov.py:292 else-after-return`
- `bin456789/reinstall trans.sh:6816 else-after-return`
- `microsoft/fhir-server src/Microsoft.Health.Fhir.SqlServer/Features/Schema/Migrations/94.sql:1364 or-chain-collapses-to-in`
- `grokability/snipe-it app/Http/Controllers/SetupController.php:213 else-after-return`
- `cloudflare/moltworker src/auth/middleware.ts:72 else-after-return`
- `ComicSparks/pikapika rust_builder/cargokit/build_tool/lib/src/builder.dart:201 else-after-return`
- `usememos/memos server/api/attachment_service_storage.go:380 if-else-returns-boolean`
- `FuelLabs/sway sway-core/src/semantic_analysis/namespace/namespace.rs:921 else-after-return`
- `ytdl-org/youtube-dl youtube_dl/downloader/rtsp.py:45 else-after-return`
- `HariSekhon/DevOps-Bash-tools cicd/gocd.sh:89 else-after-return`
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

# codeint Evaluation

Result: FAIL.
Corpus measured on 2026-11-29.
Binary: `codeint 0.9.0`.

## Machine profile

- Operating system: macos on aarch64
- CPU: Apple M5
- Logical CPUs: 10
- Memory: 32.0 GiB
- Runs per repository: 1

## Reference range panels

Each Reference range is the 10th to 90th percentile (linear interpolation) of the Production Source set ratios across the panel.
The standard deviation is the population standard deviation.

### dart

100 repositories: 30 Small, 40 Medium, 30 Large.

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Erosion | 1 | 0.262 | 0.249 | 0.189 | 0.039 | 0.497 | 0.000 | 0.824 |
| Cognitive complexity | 1 | 0.192 | 0.180 | 0.154 | 0.000 | 0.377 | 0.000 | 0.823 |
| Verbosity | 2 | 0.004 | 0.002 | 0.006 | 0.000 | 0.011 | 0.000 | 0.033 |
| Duplication | 2 | 0.128 | 0.102 | 0.104 | 0.027 | 0.256 | 0.000 | 0.558 |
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
| dart | measured | 99.86% (968597/969939) | 99.85% (968597/969963) | 99.23% (727030/732643) | 99.50% (727030/730622) | 99.99% (276153/276160) | 100.00% (276153/276153) | 297 | 0 | 1 | FAIL |
| go | measured | 99.96% (418050/418197) | 99.98% (418050/418129) | 99.96% (1311407/1311877) | 99.97% (1311407/1311725) | 99.98% (362279/362341) | 100.00% (362279/362279) | 5 | 0 | 11 | FAIL |
| php | measured | 99.81% (680716/681966) | 99.81% (680716/681967) | 99.31% (641033/645465) | 99.09% (641033/646890) | 99.99% (463261/463269) | 99.99% (463261/463290) | 102 | 0 | 6 | FAIL |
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
| morluto/rea | typescript-javascript | large | large | 878227 | 0.897 s | 1396.1 MiB | 978622 |
| keystonejs/keystone | typescript-javascript | large | large | 64285 | 0.070 s | 83.7 MiB | 913562 |
| sc-forks/solidity-coverage | typescript-javascript | small | small | 2366 | 0.014 s | 19.2 MiB | 163540 |
| aurora-opensource/streetscape.gl | typescript-javascript | medium | medium | 15481 | 0.019 s | 25.8 MiB | 805128 |
| gitkraken/vscode-gitlens | typescript-javascript | large | large | 455567 | 0.334 s | 436.1 MiB | 1363538 |
| affaan-m/ECC | typescript-javascript | large | large | 109036 | 0.241 s | 308.8 MiB | 452340 |
| deepseek-ai/deepseek-harness | typescript-javascript | large | large | 499150 | 1.343 s | 1369.5 MiB | 371724 |
| cloudflare/computer | typescript-javascript | large | large | 60576 | 0.075 s | 119.4 MiB | 808731 |
| swamp-club/swamp | typescript-javascript | large | large | 1672532 | 0.623 s | 1040.7 MiB | 2686359 |
| react/react | typescript-javascript | large | large | 137633 | 0.304 s | 295.6 MiB | 452998 |
| cloudflare/moltworker | typescript-javascript | small | small | 3988 | 0.010 s | 16.3 MiB | 380817 |
| haydenull/logseq-plugin-agenda | typescript-javascript | medium | medium | 16684 | 0.024 s | 22.9 MiB | 681449 |
| anomalyco/opencode | typescript-javascript | large | large | 866321 | 9.569 s | 1135.1 MiB | 90535 |
| guopenghui/obsidian-language-learner | typescript-javascript | small | small | 5513 | 0.009 s | 16.1 MiB | 592721 |
| vuejs/vue | typescript-javascript | medium | medium | 20865 | 0.028 s | 42.0 MiB | 747666 |
| open-slide/open-slide | typescript-javascript | large | large | 125745 | 0.055 s | 98.4 MiB | 2305110 |
| joBr99/nspanel-lovelace-ui | typescript-javascript | medium | medium | 40043 | 0.054 s | 98.1 MiB | 735316 |
| n8n-io/n8n | typescript-javascript | large | large | 2038940 | 6.085 s | 2911.1 MiB | 335096 |
| evolus/pencil | typescript-javascript | large | large | 73989 | 0.057 s | 87.8 MiB | 1300211 |
| lobehub/lobe-vidol | typescript-javascript | large | large | 79736 | 0.050 s | 65.3 MiB | 1591151 |
| firecrawl/firecrawl | typescript-javascript | large | large | 76503 | 0.117 s | 129.7 MiB | 651555 |
| oblador/react-native-animatable | typescript-javascript | small | small | 2053 | 0.008 s | 13.2 MiB | 247944 |
| appandflow/react-native-ease | typescript-javascript | small | small | 5639 | 0.618 s | 168.2 MiB | 9125 |
| DietrichGebert/ponytail | typescript-javascript | small | small | 3160 | 0.011 s | 20.5 MiB | 278890 |
| PierreBeucher/cloudypad | typescript-javascript | medium | medium | 14291 | 0.027 s | 32.8 MiB | 538233 |
| modem-dev/hunk | typescript-javascript | large | large | 132887 | 0.141 s | 223.2 MiB | 940901 |
| microsoft/vscode | typescript-javascript | large | large | 2346633 | 3.676 s | 3569.2 MiB | 638440 |
| usekaneo/kaneo | typescript-javascript | large | large | 252983 | 0.222 s | 239.2 MiB | 1141260 |
| blocktronics/moebius | typescript-javascript | medium | medium | 21458 | 0.026 s | 40.7 MiB | 834963 |
| elie222/rakazo | typescript-javascript | large | large | 497908 | 0.513 s | 811.4 MiB | 970881 |
| clash-verge-rev/clash-verge-rev | typescript-javascript | medium | medium | 45752 | 0.059 s | 74.8 MiB | 781321 |
| DevExpress/testcafe | typescript-javascript | medium | medium | 41378 | 0.118 s | 171.8 MiB | 349974 |
| webdriverio/webdriverio | typescript-javascript | large | large | 105673 | 0.186 s | 212.2 MiB | 569174 |
| anthropics/claude-code | typescript-javascript | medium | medium | 25348 | 0.145 s | 53.4 MiB | 175082 |
| mattdelacdev/WOW | typescript-javascript | small | small | 7609 | 0.013 s | 17.3 MiB | 583887 |
| PicGo/PicGo-Core | typescript-javascript | medium | medium | 12133 | 0.017 s | 28.2 MiB | 716193 |
| hiteshchoudhary/apihub | typescript-javascript | medium | medium | 23655 | 0.025 s | 25.0 MiB | 950078 |
| swimlane/ngx-graph | typescript-javascript | small | small | 7429 | 0.013 s | 19.8 MiB | 560228 |
| iptv-org/iptv | typescript-javascript | small | small | 3762 | 0.011 s | 17.6 MiB | 346291 |
| kody-hq/kody | typescript-javascript | large | large | 862054 | 1.161 s | 681.6 MiB | 742400 |
| vercel/next.js | typescript-javascript | large | large | 1148860 | 15.237 s | 1866.4 MiB | 75401 |
| sghall/resonance | typescript-javascript | small | small | 4507 | 0.010 s | 16.3 MiB | 439754 |
| jae-jae/Camtd | typescript-javascript | medium | medium | 17893 | 0.471 s | 217.6 MiB | 38016 |
| garrytan/gstack | typescript-javascript | large | large | 150277 | 0.451 s | 674.6 MiB | 333082 |
| stablyai/orca | typescript-javascript | large | large | 3455327 | 3.274 s | 2479.7 MiB | 1055437 |
| reactjs/zh-hans.react.dev | typescript-javascript | medium | medium | 46030 | 0.038 s | 48.4 MiB | 1208348 |
| excalidraw/excalidraw | typescript-javascript | large | large | 129323 | 0.070 s | 96.6 MiB | 1852379 |
| anvaka/city-roads | typescript-javascript | small | small | 2711 | 0.016 s | 13.7 MiB | 174288 |
| LING71671/Open-ClaudeCode | typescript-javascript | large | large | 420498 | 4.466 s | 703.2 MiB | 94147 |
| shadcn-ui/ui | typescript-javascript | large | large | 415871 | 0.479 s | 414.2 MiB | 869074 |
| Denrox/nestjs-microservices-example | typescript-javascript | small | small | 2308 | 0.013 s | 14.2 MiB | 181865 |
| earendil-works/pi | typescript-javascript | large | large | 338013 | 0.449 s | 587.4 MiB | 753095 |
| nodejs/node | typescript-javascript | large | large | 354321 | 2.148 s | 1400.2 MiB | 164979 |
| purifycss/purifycss | typescript-javascript | small | small | 2022 | 0.011 s | 14.4 MiB | 188181 |
| seo-skills/seo-audit-skill | typescript-javascript | large | large | 59183 | 0.052 s | 51.7 MiB | 1133637 |
| TauricResearch/TradingAgents | typescript-javascript | medium | medium | 27453 | 0.031 s | 45.5 MiB | 898527 |
| a-ghorbani/pocketpal-ai | typescript-javascript | large | large | 100676 | 0.121 s | 159.6 MiB | 830055 |
| Leonxlnx/taste-skill | typescript-javascript | medium | medium | 37977 | 0.080 s | 86.2 MiB | 472190 |
| ChrisAbdo/MotionVariants | typescript-javascript | small | small | 4167 | 0.009 s | 14.0 MiB | 484713 |
| addyosmani/agent-skills | typescript-javascript | small | small | 5321 | 0.013 s | 19.7 MiB | 397350 |
| codebymitch/TitanBot | typescript-javascript | medium | medium | 44312 | 0.035 s | 37.4 MiB | 1262239 |
| DataV-Team/DataV-React | typescript-javascript | small | small | 4511 | 0.012 s | 15.0 MiB | 391744 |
| yang991178/fluent-reader | typescript-javascript | medium | medium | 16354 | 0.428 s | 48.0 MiB | 38235 |
| mulaRahul/keyviz | typescript-javascript | small | small | 8592 | 0.024 s | 25.8 MiB | 358118 |
| shahabyazdi/react-multi-date-picker | typescript-javascript | medium | medium | 17903 | 0.013 s | 21.6 MiB | 1387677 |
| Netflix-Skunkworks/sketchy | typescript-javascript | small | small | 2703 | 0.008 s | 14.5 MiB | 318353 |
| star-history/star-history | typescript-javascript | small | small | 7060 | 0.012 s | 18.3 MiB | 587470 |
| bevacqua/react-dragula | typescript-javascript | medium | medium | 11927 | 0.019 s | 23.5 MiB | 633798 |
| axios/axios | typescript-javascript | small | small | 8576 | 0.028 s | 40.0 MiB | 310595 |
| sindresorhus/ora | typescript-javascript | small | small | 4447 | 0.013 s | 15.2 MiB | 332423 |
| modelcontextprotocol/modelcontextprotocol | typescript-javascript | small | small | 6393 | 0.025 s | 20.7 MiB | 250864 |
| jenissimo/unfake.js | typescript-javascript | small | small | 4207 | 0.034 s | 31.3 MiB | 122561 |
| zuiidea/antd-admin | typescript-javascript | medium | medium | 10417 | 0.023 s | 25.8 MiB | 445839 |
| dreamhunter2333/chatgpt-tarot-divination | typescript-javascript | small | small | 2989 | 0.015 s | 15.9 MiB | 198939 |
| GoogleCloudPlatform/knowledge-catalog | typescript-javascript | medium | medium | 36146 | 0.074 s | 108.2 MiB | 491730 |
| runtipi/runtipi | typescript-javascript | medium | medium | 25843 | 0.053 s | 52.7 MiB | 491240 |
| OpenCut-app/OpenCut | typescript-javascript | small | small | 6539 | 0.014 s | 19.5 MiB | 466535 |
| bpmn-io/bpmn-js | typescript-javascript | medium | medium | 17481 | 0.155 s | 60.2 MiB | 112959 |
| Raathigesh/fabulous | typescript-javascript | small | small | 3136 | 0.011 s | 14.9 MiB | 296779 |
| sinonjs/sinon | typescript-javascript | small | small | 4942 | 0.046 s | 35.1 MiB | 107152 |
| tailwindlabs/tailwindcss | typescript-javascript | medium | medium | 32288 | 0.100 s | 81.5 MiB | 324031 |
| githubdulong/Script | typescript-javascript | medium | medium | 17260 | 0.037 s | 53.0 MiB | 472546 |
| voidcosmos/npkill | typescript-javascript | small | small | 8582 | 0.012 s | 21.9 MiB | 715878 |
| puppeteer/puppeteer | typescript-javascript | medium | medium | 45921 | 0.055 s | 80.0 MiB | 840681 |
| louislam/uptime-kuma | typescript-javascript | medium | medium | 39388 | 0.037 s | 54.8 MiB | 1078782 |
| microsoft/fast | typescript-javascript | medium | medium | 25172 | 0.096 s | 89.2 MiB | 263509 |
| nexu-io/codex-slides | typescript-javascript | medium | medium | 32212 | 0.020 s | 38.2 MiB | 1625271 |
| zulip/zulip-desktop | typescript-javascript | small | small | 6618 | 0.011 s | 17.5 MiB | 589194 |
| Egonex-AI/Understand-Anything | typescript-javascript | medium | medium | 33734 | 0.054 s | 66.7 MiB | 620294 |
| adamwdraper/Numeral-js | typescript-javascript | small | small | 4554 | 0.022 s | 20.3 MiB | 208115 |
| modelcontextprotocol/servers | typescript-javascript | medium | medium | 18539 | 0.030 s | 54.1 MiB | 609114 |
| margelo/react-native-vision-camera | typescript-javascript | medium | medium | 12773 | 0.027 s | 30.3 MiB | 476427 |
| ChatGPTNextWeb/NextChat | typescript-javascript | medium | medium | 37605 | 0.023 s | 44.5 MiB | 1628621 |
| taskforcesh/bullmq | typescript-javascript | medium | medium | 20633 | 0.138 s | 152.8 MiB | 149407 |
| pastelsky/bundlephobia | typescript-javascript | medium | medium | 30877 | 0.028 s | 37.6 MiB | 1099734 |
| unicity-sphere/sphere | typescript-javascript | medium | medium | 40348 | 0.038 s | 63.2 MiB | 1066280 |
| ntegrals/openbrowser | typescript-javascript | medium | medium | 13870 | 0.012 s | 23.5 MiB | 1182090 |
| ruanyf/webpack-demos | typescript-javascript | medium | medium | 48622 | 0.089 s | 104.4 MiB | 547248 |
| Fission-AI/OpenSpec | typescript-javascript | medium | medium | 36481 | 0.074 s | 116.3 MiB | 494478 |
| Eugeny/tabby | typescript-javascript | medium | medium | 26691 | 0.037 s | 45.0 MiB | 715293 |
| ultraworkers/claw-code | rust | large | large | 66932 | 0.129 s | 134.0 MiB | 518455 |
| SeaQL/sea-orm | rust | large | large | 71106 | 0.234 s | 202.4 MiB | 303430 |
| farion1231/cc-switch | rust | large | large | 180756 | 0.423 s | 344.7 MiB | 427763 |
| chenxiaolong/avbroot | rust | medium | medium | 21705 | 0.038 s | 54.5 MiB | 567095 |
| openai/codex | rust | large | large | 923524 | 3.724 s | 1697.8 MiB | 247979 |
| pkgxdev/pkgx | rust | small | small | 2566 | 0.011 s | 18.0 MiB | 224151 |
| rustdesk/rustdesk | rust | large | large | 153705 | 0.196 s | 216.4 MiB | 785217 |
| funstory-ai/BabelDOC | rust | medium | medium | 40655 | 0.168 s | 124.8 MiB | 242037 |
| lanyeeee/copymanga-downloader | rust | small | small | 5410 | 0.017 s | 25.1 MiB | 318094 |
| ki-editor/ki-editor | rust | large | large | 57827 | 0.078 s | 114.7 MiB | 739616 |
| pbakaus/impeccable | rust | large | large | 174633 | 0.675 s | 698.5 MiB | 258751 |
| H-M-H/Weylus | rust | small | small | 5631 | 0.016 s | 25.3 MiB | 348133 |
| estuary/flow | rust | large | large | 218496 | 1.009 s | 841.7 MiB | 216509 |
| tauri-apps/tauri | rust | large | large | 72342 | 0.539 s | 120.3 MiB | 134278 |
| messense/jieba-rs | rust | small | small | 2721 | 0.016 s | 23.9 MiB | 165109 |
| jely2002/youtube-dl-gui | rust | small | small | 8544 | 0.030 s | 33.7 MiB | 289020 |
| matthiaskrgr/cargo-cache | rust | small | small | 6072 | 0.022 s | 26.2 MiB | 277771 |
| lune-org/lune | rust | medium | medium | 16834 | 0.036 s | 39.5 MiB | 462170 |
| FyroxEngine/Fyrox | rust | large | large | 208676 | 0.757 s | 263.8 MiB | 275804 |
| zed-industries/zed | rust | large | large | 990700 | 2.729 s | 1333.0 MiB | 363035 |
| bottlerocket-os/bottlerocket | rust | small | small | 9590 | 0.105 s | 31.8 MiB | 91297 |
| astral-sh/uv | rust | large | large | 202794 | 1.404 s | 448.6 MiB | 144456 |
| linebender/druid | rust | medium | medium | 39982 | 0.069 s | 79.7 MiB | 578983 |
| GaoSSR/best-claude-hud | rust | small | small | 8948 | 0.028 s | 29.3 MiB | 323570 |
| rtk-ai/rtk | rust | large | large | 85424 | 0.222 s | 166.4 MiB | 385184 |
| loco-rs/loco | rust | medium | medium | 28842 | 0.133 s | 80.4 MiB | 216546 |
| unionlabs/union | rust | large | large | 181032 | 2.274 s | 1304.9 MiB | 79613 |
| bbqsrc/cargo-ndk | rust | small | small | 2131 | 0.013 s | 16.9 MiB | 164991 |
| dani-garcia/vaultwarden | rust | medium | medium | 31443 | 0.061 s | 81.5 MiB | 519680 |
| skymanbp/autoshade | rust | large | large | 101641 | 0.282 s | 292.8 MiB | 360075 |
| BurntSushi/ripgrep | rust | medium | medium | 25014 | 0.064 s | 80.9 MiB | 388395 |
| humblepenguinn/envio | rust | small | small | 5089 | 0.040 s | 22.6 MiB | 126003 |
| ccfddl/ccf-deadlines | rust | small | small | 8344 | 0.147 s | 34.8 MiB | 56672 |
| image-rs/imageproc | rust | small | small | 9145 | 0.125 s | 38.1 MiB | 73041 |
| openinterpreter/openinterpreter | rust | large | large | 752904 | 2.363 s | 1325.0 MiB | 318646 |
| qarmin/szyszka | rust | small | small | 3070 | 0.016 s | 18.5 MiB | 193002 |
| alacritty/alacritty | rust | medium | medium | 20755 | 0.039 s | 56.4 MiB | 535974 |
| paradedb/paradedb | rust | large | large | 155080 | 0.338 s | 276.1 MiB | 459282 |
| winnow-rs/winnow | rust | medium | medium | 11538 | 0.063 s | 59.7 MiB | 182145 |
| jpochyla/psst | rust | medium | medium | 19116 | 0.103 s | 39.6 MiB | 184771 |
| k06a/macpow | rust | small | small | 7311 | 0.022 s | 30.1 MiB | 333290 |
| databendlabs/databend | rust | large | large | 673349 | 1.850 s | 930.3 MiB | 364023 |
| apollographql/router | rust | large | large | 228867 | 0.504 s | 368.7 MiB | 454254 |
| tw93/Pake | rust | small | small | 9868 | 0.029 s | 48.3 MiB | 336612 |
| 1Password/arboard | rust | small | small | 2592 | 0.097 s | 17.7 MiB | 26658 |
| sharkdp/bat | rust | small | small | 8634 | 0.079 s | 56.3 MiB | 108719 |
| omerbenamram/evtx | rust | medium | medium | 16971 | 0.148 s | 62.7 MiB | 114853 |
| FuelLabs/sway | rust | large | large | 177626 | 0.411 s | 229.7 MiB | 432468 |
| actix/actix | rust | small | small | 5523 | 0.020 s | 27.2 MiB | 275849 |
| torrentplayer/torrentplayer | rust | medium | medium | 37094 | 0.414 s | 90.5 MiB | 89643 |
| starship/starship | rust | medium | medium | 20476 | 0.070 s | 53.5 MiB | 290885 |
| storytold/effectcraft | rust | large | large | 296619 | 1.118 s | 712.1 MiB | 265312 |
| superradcompany/microsandbox | rust | large | large | 302529 | 0.784 s | 484.9 MiB | 385929 |
| wasm-bindgen/wasm-bindgen | rust | large | large | 295349 | 1.382 s | 587.8 MiB | 213748 |
| LLukas22/Jellyswarrm | rust | medium | medium | 44746 | 0.083 s | 79.3 MiB | 537405 |
| typst/typst | rust | large | large | 95614 | 0.357 s | 169.0 MiB | 267937 |
| kata-containers/kata-containers | rust | large | large | 139677 | 0.454 s | 296.2 MiB | 307400 |
| EpicGames/lore | rust | large | large | 331667 | 1.310 s | 978.0 MiB | 253150 |
| crocuda/pipelight | rust | small | small | 6469 | 0.033 s | 23.1 MiB | 197070 |
| FuelLabs/fuel-core | rust | large | large | 98333 | 0.379 s | 151.2 MiB | 259278 |
| spacejam/sled | rust | small | small | 6000 | 0.021 s | 32.3 MiB | 283024 |
| bytestring-net/bevy_lunex | rust | small | small | 4635 | 0.026 s | 33.8 MiB | 175708 |
| Morganamilo/paru | rust | medium | medium | 10753 | 0.082 s | 39.1 MiB | 131767 |
| yuxino/Mimi | rust | large | large | 77176 | 0.245 s | 192.3 MiB | 315476 |
| vercel-labs/agent-browser | rust | large | large | 93180 | 0.843 s | 259.0 MiB | 110577 |
| pydantic/monty | rust | large | large | 142931 | 0.368 s | 315.8 MiB | 388399 |
| mfontanini/presenterm | rust | medium | medium | 16815 | 0.031 s | 41.8 MiB | 540751 |
| j178/prek | rust | medium | medium | 34936 | 0.087 s | 82.0 MiB | 401260 |
| rust-num/num-traits | rust | small | small | 3784 | 0.025 s | 26.5 MiB | 151933 |
| clojure-rs/ClojureRS | rust | small | small | 4995 | 0.020 s | 23.2 MiB | 249057 |
| vi/websocat | rust | small | small | 9867 | 0.021 s | 29.0 MiB | 475912 |
| sharkdp/fd | rust | small | small | 3373 | 0.021 s | 22.6 MiB | 161535 |
| crossbeam-rs/crossbeam | rust | medium | medium | 13785 | 0.053 s | 69.6 MiB | 261076 |
| tower-rs/tower-http | rust | medium | medium | 13371 | 0.037 s | 45.0 MiB | 360931 |
| RustCrypto/AEADs | rust | small | small | 4486 | 0.028 s | 38.6 MiB | 159706 |
| Leafwing-Studios/leafwing-input-manager | rust | small | small | 7882 | 0.028 s | 40.7 MiB | 283546 |
| FuelLabs/fuels-rs | rust | medium | medium | 16058 | 0.051 s | 53.3 MiB | 316387 |
| Nazariglez/notan | rust | medium | medium | 18640 | 0.070 s | 41.8 MiB | 267885 |
| unicity-aos/aos-ce | rust | medium | medium | 37509 | 0.070 s | 80.2 MiB | 535130 |
| anza-xyz/pinocchio | rust | medium | medium | 17271 | 0.044 s | 57.4 MiB | 392284 |
| pop-os/libcosmic | rust | medium | medium | 45933 | 0.075 s | 69.6 MiB | 615636 |
| neon-bindings/neon | rust | medium | medium | 13868 | 0.034 s | 46.3 MiB | 413205 |
| RoaringBitmap/roaring-rs | rust | small | small | 8686 | 0.033 s | 41.3 MiB | 261937 |
| Ruddle/Fomos | rust | small | small | 6856 | 0.017 s | 23.0 MiB | 413834 |
| fwdai/rowel | rust | medium | medium | 45674 | 0.135 s | 139.4 MiB | 339201 |
| cjpais/Handy | rust | medium | medium | 23081 | 0.053 s | 68.1 MiB | 434997 |
| cross-rs/cross | rust | medium | medium | 11551 | 0.026 s | 38.4 MiB | 438998 |
| pls-rs/pls | rust | small | small | 3981 | 0.019 s | 23.4 MiB | 209684 |
| AlexsJones/llmfit | rust | medium | medium | 37486 | 0.072 s | 108.5 MiB | 521535 |
| zerobrewhq/zerobrew | rust | medium | medium | 14252 | 0.035 s | 46.7 MiB | 404742 |
| paperclip-rs/paperclip | rust | medium | medium | 13889 | 0.036 s | 41.1 MiB | 390103 |
| ck-zhang/reddix | rust | medium | medium | 16789 | 0.054 s | 47.9 MiB | 313507 |
| fujiapple852/trippy | rust | medium | medium | 17119 | 0.048 s | 56.0 MiB | 359324 |
| alloy-rs/core | rust | medium | medium | 32530 | 0.067 s | 79.8 MiB | 483108 |
| napi-rs/napi-rs | rust | medium | medium | 48962 | 0.803 s | 249.2 MiB | 60941 |
| jeremychone/rust-genai | rust | medium | medium | 18076 | 0.061 s | 53.6 MiB | 297613 |
| tokio-rs/axum | rust | medium | medium | 16103 | 0.065 s | 59.1 MiB | 248268 |
| rust-lang/rustup | rust | medium | medium | 15159 | 0.053 s | 64.7 MiB | 284465 |
| actix/actix-web | rust | medium | medium | 36952 | 0.084 s | 88.3 MiB | 437988 |
| tokio-rs/tracing | rust | medium | medium | 23328 | 0.076 s | 81.7 MiB | 305106 |
| coollabsio/coolify | php | large | large | 227555 | 5.944 s | 609.9 MiB | 38286 |
| kanboard/kanboard | php | large | large | 117429 | 0.833 s | 195.0 MiB | 140982 |
| bobthecow/psysh | php | medium | medium | 36911 | 0.046 s | 58.7 MiB | 808233 |
| laravel/framework | php | large | large | 132960 | 0.415 s | 303.5 MiB | 320167 |
| googleapis/google-api-php-client | php | small | small | 3169 | 0.010 s | 14.9 MiB | 318277 |
| symfony/console | php | medium | medium | 17886 | 0.031 s | 45.3 MiB | 580908 |
| nuxsmin/sysPass | php | large | large | 61038 | 0.245 s | 184.6 MiB | 248703 |
| symfony/symfony | php | large | large | 1030120 | 1.238 s | 1127.8 MiB | 831935 |
| doctrine/dbal | php | medium | medium | 31726 | 0.048 s | 38.2 MiB | 662490 |
| composer/composer | php | large | large | 50034 | 0.051 s | 51.2 MiB | 980751 |
| pterodactyl/panel | php | medium | medium | 26410 | 0.457 s | 167.9 MiB | 57793 |
| SolidInvoice/SolidInvoice | php | large | large | 68748 | 0.141 s | 108.7 MiB | 488492 |
| monicahq/monica | php | large | large | 171658 | 0.300 s | 257.8 MiB | 571374 |
| firefly-iii/firefly-iii | php | large | large | 109763 | 0.394 s | 157.0 MiB | 278430 |
| krayin/laravel-crm | php | large | large | 59939 | 0.587 s | 205.2 MiB | 102044 |
| dingo/api | php | small | small | 4250 | 0.012 s | 14.8 MiB | 352300 |
| livewire/livewire | php | medium | medium | 21413 | 0.079 s | 58.4 MiB | 272505 |
| RSS-Bridge/rss-bridge | php | large | large | 74110 | 0.031 s | 55.2 MiB | 2387093 |
| guzzle/guzzle | php | medium | medium | 12931 | 0.048 s | 50.2 MiB | 270951 |
| phpDocumentor/ReflectionDocBlock | php | small | small | 3222 | 0.014 s | 15.2 MiB | 225536 |
| PHPMailer/PHPMailer | php | small | small | 5717 | 0.014 s | 18.7 MiB | 401085 |
| PrestaShop/PrestaShop | php | large | large | 385016 | 1.674 s | 729.8 MiB | 230030 |
| DesignPatternsPHP/DesignPatternsPHP | php | small | small | 2018 | 0.017 s | 12.6 MiB | 116424 |
| matomo-org/matomo | php | large | large | 273264 | 2.002 s | 683.1 MiB | 136502 |
| solidtime-io/solidtime | php | medium | medium | 25908 | 2.438 s | 145.6 MiB | 10628 |
| phpDocumentor/TypeResolver | php | small | small | 2654 | 0.065 s | 50.0 MiB | 40645 |
| TasmoAdmin/TasmoAdmin | php | small | small | 6382 | 0.017 s | 23.4 MiB | 366262 |
| Seldaek/monolog | php | small | small | 8691 | 0.015 s | 19.9 MiB | 593629 |
| sebastianbergmann/phpunit | php | large | large | 85993 | 0.244 s | 121.9 MiB | 352561 |
| fruitcake/laravel-debugbar | php | small | small | 5231 | 0.014 s | 18.9 MiB | 380621 |
| sebastianbergmann/php-code-coverage | php | medium | medium | 16042 | 0.084 s | 45.6 MiB | 190482 |
| ellite/Wallos | php | medium | medium | 46835 | 0.854 s | 72.4 MiB | 54830 |
| FTXInfotech/laravel-adminpanel | php | medium | medium | 12612 | 0.438 s | 351.2 MiB | 28812 |
| bcit-ci/CodeIgniter | php | medium | medium | 28489 | 0.029 s | 34.0 MiB | 990358 |
| nikic/PHP-Parser | php | medium | medium | 17251 | 0.056 s | 44.8 MiB | 305348 |
| owncloud/core | php | large | large | 116050 | 0.257 s | 240.5 MiB | 451063 |
| commerceguys/addressing | php | small | small | 5217 | 0.010 s | 16.2 MiB | 499888 |
| koel/koel | php | medium | medium | 41428 | 0.146 s | 103.0 MiB | 282914 |
| cakephp/cakephp | php | large | large | 77300 | 0.150 s | 170.6 MiB | 514779 |
| aimeos/aimeos-laravel | php | small | small | 2500 | 0.010 s | 13.4 MiB | 253990 |
| briannesbitt/Carbon | php | medium | medium | 30625 | 0.121 s | 92.2 MiB | 253689 |
| symfony/http-foundation | php | small | small | 9108 | 0.020 s | 25.1 MiB | 460638 |
| Sylius/Sylius | php | large | large | 172192 | 0.363 s | 232.4 MiB | 473799 |
| getgrav/grav | php | large | large | 70378 | 0.189 s | 87.5 MiB | 372772 |
| swlib/saber | php | small | small | 2334 | 0.015 s | 11.3 MiB | 152669 |
| phpspec/prophecy | php | small | small | 9821 | 0.025 s | 15.9 MiB | 393192 |
| grokability/snipe-it | php | large | large | 583444 | 2.368 s | 619.5 MiB | 246381 |
| barryvdh/laravel-ide-helper | php | small | small | 3677 | 0.016 s | 16.8 MiB | 226193 |
| crater-invoice-inc/crater | php | medium | medium | 29109 | 6.986 s | 567.1 MiB | 4167 |
| osgochina/swoole-crontab | php | small | small | 4970 | 0.853 s | 284.9 MiB | 5827 |
| opencart/opencart | php | large | large | 92137 | 7.561 s | 1461.0 MiB | 12186 |
| zdhxiong/mdclub | php | medium | medium | 11555 | 0.029 s | 22.1 MiB | 405109 |
| Intervention/image | php | medium | medium | 17000 | 0.078 s | 52.3 MiB | 218451 |
| symfony/http-kernel | php | medium | medium | 11930 | 0.035 s | 32.8 MiB | 336508 |
| Las-Fuerzas-Del-Cielo/Sistema-Anti-Fraude-Electoral | php | large | large | 102997 | 0.042 s | 61.2 MiB | 2429929 |
| phpstan/phpstan | php | small | small | 2563 | 0.024 s | 23.4 MiB | 106223 |
| fightbulc/moment.php | php | small | small | 3033 | 0.014 s | 13.8 MiB | 214032 |
| digininja/DVWA | php | small | small | 8614 | 0.018 s | 20.4 MiB | 483858 |
| tedious/Stash | php | small | small | 2406 | 0.013 s | 13.6 MiB | 180589 |
| PHPOffice/PhpSpreadsheet | php | large | large | 106653 | 0.161 s | 175.7 MiB | 662402 |
| phpmyadmin/phpmyadmin | php | large | large | 96506 | 0.156 s | 126.8 MiB | 620028 |
| pdepend/pdepend | php | medium | medium | 19580 | 0.085 s | 70.1 MiB | 230473 |
| vrana/adminer | php | medium | medium | 38034 | 0.029 s | 46.5 MiB | 1300048 |
| thephpleague/flysystem | php | medium | medium | 10123 | 0.016 s | 21.8 MiB | 640191 |
| PHP-CS-Fixer/PHP-CS-Fixer | php | large | large | 63682 | 0.171 s | 207.1 MiB | 373303 |
| web-token/jwt-framework | php | medium | medium | 28687 | 0.058 s | 56.5 MiB | 496788 |
| filp/whoops | php | small | small | 2157 | 0.011 s | 17.2 MiB | 200223 |
| symfony/polyfill-mbstring | php | small | small | 4626 | 0.008 s | 13.1 MiB | 600045 |
| CodepadME/laravel-tricks | php | small | small | 3615 | 0.037 s | 31.4 MiB | 97292 |
| wallabag/wallabag | php | medium | medium | 20514 | 0.091 s | 52.9 MiB | 224422 |
| predis/predis | php | medium | medium | 22594 | 0.093 s | 76.3 MiB | 243559 |
| mlazarov/supervisord-monitor | php | medium | medium | 24568 | 0.062 s | 31.7 MiB | 396270 |
| spatie/laravel-permission | php | small | small | 2608 | 0.019 s | 23.7 MiB | 137867 |
| pgrimaud/instagram-user-feed | php | small | small | 6126 | 0.013 s | 15.9 MiB | 470011 |
| HaschekSolutions/pictshare | php | small | small | 4669 | 0.056 s | 31.5 MiB | 83969 |
| SpartnerNL/Laravel-Excel | php | small | small | 7326 | 0.020 s | 21.1 MiB | 373294 |
| phparkitect/arkitect | php | small | small | 4848 | 0.016 s | 19.6 MiB | 299166 |
| ramsey/uuid | php | small | small | 4424 | 0.016 s | 22.8 MiB | 271209 |
| typecho/typecho | php | medium | medium | 23232 | 0.160 s | 51.9 MiB | 145309 |
| atymic/twitter | php | small | small | 2533 | 0.009 s | 12.7 MiB | 286841 |
| aureuserp/aureuserp | php | large | large | 429338 | 2.056 s | 538.9 MiB | 208818 |
| phacility/phabricator | php | large | large | 482175 | 0.513 s | 312.8 MiB | 939796 |
| PHPOffice/PHPWord | php | medium | medium | 27074 | 0.072 s | 47.7 MiB | 376812 |
| AdvancedCustomFields/acf | php | medium | medium | 35689 | 0.143 s | 126.4 MiB | 249155 |
| Leantime/leantime | php | large | large | 79468 | 0.266 s | 173.2 MiB | 299020 |
| pestphp/pest | php | medium | medium | 21066 | 0.036 s | 38.3 MiB | 581003 |
| WINBIGFOX/TimeScribe | php | medium | medium | 15695 | 0.033 s | 27.7 MiB | 471726 |
| investbrainapp/investbrain | php | medium | medium | 11589 | 0.787 s | 163.8 MiB | 14729 |
| dompdf/dompdf | php | medium | medium | 22191 | 0.022 s | 27.0 MiB | 1014110 |
| octobercms/october | php | large | large | 119795 | 9.526 s | 876.8 MiB | 12576 |
| roundcube/roundcubemail | php | large | large | 63416 | 0.189 s | 93.1 MiB | 335181 |
| libretime/libretime | php | large | large | 90706 | 2.301 s | 196.0 MiB | 39422 |
| z-song/laravel-admin | php | medium | medium | 23640 | 0.111 s | 64.0 MiB | 213809 |
| laramint/laravel-brain | php | medium | medium | 23558 | 0.522 s | 212.0 MiB | 45118 |
| nextcloud/all-in-one | php | medium | medium | 12857 | 0.018 s | 23.8 MiB | 733242 |
| open-telemetry/opentelemetry-php | php | medium | medium | 27889 | 0.099 s | 58.8 MiB | 281592 |
| anonaddy/anonaddy | php | medium | medium | 36453 | 0.040 s | 42.5 MiB | 900142 |
| vanilophp/framework | php | medium | medium | 20014 | 0.040 s | 38.8 MiB | 499785 |
| Codeception/Codeception | php | medium | medium | 15208 | 0.033 s | 27.8 MiB | 464892 |
| webonyx/graphql-php | php | medium | medium | 21389 | 0.036 s | 39.2 MiB | 591777 |
| flutter/flutter | dart | large | large | 807242 | 2.097 s | 1245.5 MiB | 384929 |
| firebase/flutterfire | dart | large | large | 64761 | 0.188 s | 105.1 MiB | 344203 |
| AppFlowy-IO/AppFlowy | dart | large | large | 229243 | 0.345 s | 227.8 MiB | 665180 |
| ABausG/home_widget | dart | medium | medium | 31117 | 0.078 s | 48.6 MiB | 399211 |
| chen08209/FlClash | dart | large | large | 135119 | 0.305 s | 221.3 MiB | 442933 |
| lollipopkit/flutter_server_box | dart | large | large | 246268 | 1.601 s | 562.4 MiB | 153859 |
| namanshergill/diohub | dart | large | large | 57772 | 0.090 s | 48.5 MiB | 645159 |
| brianegan/flutter_architecture_samples | dart | medium | medium | 12616 | 0.177 s | 27.2 MiB | 71097 |
| Predidit/Kazumi | dart | large | large | 65967 | 0.044 s | 39.5 MiB | 1487220 |
| simplezhli/flutter_deer | dart | medium | medium | 16839 | 0.027 s | 19.6 MiB | 630790 |
| Davies-K/Taskez | dart | small | small | 8239 | 0.011 s | 15.4 MiB | 750960 |
| Sle2p/AniCh | dart | medium | medium | 27488 | 0.040 s | 34.9 MiB | 693920 |
| OpenStrap/edge | dart | large | large | 153065 | 0.222 s | 238.8 MiB | 688595 |
| ComicSparks/pikapika | dart | medium | medium | 31946 | 0.061 s | 41.4 MiB | 525299 |
| alibaba/flutter-go | dart | medium | medium | 26521 | 0.027 s | 28.8 MiB | 976714 |
| nightmare-space/any_share | dart | small | small | 9122 | 0.029 s | 18.2 MiB | 315947 |
| ImranR98/Obtainium | dart | medium | medium | 33892 | 0.028 s | 40.2 MiB | 1220441 |
| alibaba/fish-redux | dart | small | small | 4484 | 0.015 s | 19.6 MiB | 299851 |
| yako-dev/flutter-settings-ui | dart | medium | medium | 16908 | 0.023 s | 23.4 MiB | 737096 |
| getlantern/lantern | dart | medium | medium | 46251 | 0.087 s | 68.1 MiB | 533818 |
| sunarya-thito/shadcn_flutter | dart | large | large | 132538 | 0.118 s | 105.8 MiB | 1127196 |
| xiaoyaocz/dart_simple_live | dart | medium | medium | 39907 | 0.060 s | 38.3 MiB | 664716 |
| UnboundTechCo/defyxVPN | dart | medium | medium | 21628 | 0.026 s | 27.7 MiB | 836774 |
| bagisto/opensource-ecommerce-mobile-app | dart | large | large | 71308 | 0.051 s | 49.8 MiB | 1396479 |
| dart-lang/pub-dev | dart | large | large | 66434 | 0.133 s | 91.0 MiB | 500697 |
| CarGuo/gsy_github_app_flutter | dart | medium | medium | 36339 | 0.034 s | 42.2 MiB | 1072804 |
| wanghongenpin/proxypin | dart | large | large | 67319 | 0.056 s | 69.2 MiB | 1194370 |
| 2d-inc/HistoryOfEverything | dart | small | small | 4833 | 0.011 s | 14.0 MiB | 435036 |
| Notsfsssf/pixez-flutter | dart | large | large | 62354 | 0.159 s | 139.0 MiB | 393328 |
| cfug/dio | dart | small | small | 7698 | 0.022 s | 23.3 MiB | 347024 |
| samarthagarwal/FlutterScreens | dart | small | small | 3362 | 0.009 s | 13.0 MiB | 386017 |
| ubuntu/app-center | dart | medium | medium | 19309 | 0.029 s | 35.6 MiB | 662704 |
| felangel/bloc | dart | medium | medium | 11606 | 0.047 s | 42.2 MiB | 244486 |
| Canardoux/flutter_sound | dart | small | small | 6988 | 0.018 s | 29.8 MiB | 394555 |
| flutterchina/flukit | dart | small | small | 4586 | 0.009 s | 13.6 MiB | 521462 |
| jonataslaw/getx | dart | medium | medium | 15922 | 0.021 s | 24.8 MiB | 742654 |
| jiangtian616/JHenTai | dart | large | large | 56631 | 0.097 s | 62.2 MiB | 586504 |
| flame-engine/flame | dart | large | large | 102657 | 0.129 s | 125.6 MiB | 798835 |
| miru-project/miru-app | dart | medium | medium | 19261 | 0.037 s | 34.2 MiB | 518663 |
| KaringX/clashmi | dart | medium | medium | 35882 | 0.956 s | 198.5 MiB | 37548 |
| Sky24n/flutter_wanandroid | dart | small | small | 7314 | 0.013 s | 17.6 MiB | 566517 |
| StacDev/stac | dart | medium | medium | 46713 | 0.072 s | 68.6 MiB | 646419 |
| ComicSparks/jasmine | dart | medium | medium | 19537 | 0.020 s | 25.0 MiB | 996792 |
| mirarr-app/network-checker | dart | medium | medium | 47487 | 0.031 s | 36.9 MiB | 1508346 |
| btwld/fvm | dart | small | small | 9465 | 0.028 s | 31.0 MiB | 342978 |
| RivaanRanawat/instagram-flutter-clone | dart | small | small | 2253 | 0.009 s | 11.7 MiB | 261457 |
| liuchuancong/pure_live_TV | dart | large | large | 101277 | 0.181 s | 141.2 MiB | 558567 |
| 4seer/openflutterecommerceapp | dart | medium | medium | 14298 | 0.020 s | 19.4 MiB | 726529 |
| jesusrp98/spacex-go | dart | small | small | 6157 | 0.013 s | 15.7 MiB | 492330 |
| rrousselGit/provider | dart | small | small | 4209 | 0.024 s | 22.0 MiB | 178802 |
| appshubcc/Bettbox | dart | large | large | 116100 | 0.304 s | 248.3 MiB | 382231 |
| appditto/natrium_wallet_flutter | dart | medium | medium | 26770 | 0.032 s | 40.9 MiB | 846473 |
| Regncreative/PulseDiagnostics | dart | medium | medium | 41735 | 0.043 s | 43.9 MiB | 973760 |
| echo-loop/Echo-Loop | dart | large | large | 182413 | 0.344 s | 227.7 MiB | 529674 |
| pawlik92/flutter_whirlpool | dart | small | small | 2303 | 0.007 s | 11.8 MiB | 325240 |
| bepass-org/oblivion | dart | medium | medium | 12297 | 0.026 s | 31.1 MiB | 478059 |
| Tencent/mxflutter | dart | large | large | 86909 | 0.398 s | 83.3 MiB | 218329 |
| harmonoid/harmonoid | dart | medium | medium | 25140 | 0.035 s | 36.0 MiB | 727566 |
| ionicfirebaseapp/getwidget | dart | medium | medium | 11792 | 0.019 s | 25.1 MiB | 609277 |
| aaronoe/FlutterCinematic | dart | small | small | 2000 | 0.007 s | 11.4 MiB | 286713 |
| Chevey339/kelivo | dart | large | large | 660589 | 3.880 s | 728.5 MiB | 170250 |
| hacktons/convex_bottom_bar | dart | small | small | 2492 | 0.009 s | 12.0 MiB | 268254 |
| sdegenaar/liquid_glass_widgets | dart | large | large | 96131 | 0.093 s | 118.6 MiB | 1034807 |
| mhmzdev/the-holy-quran-app | dart | small | small | 4017 | 0.013 s | 15.9 MiB | 299936 |
| hamaluik/timecop | dart | small | small | 8733 | 0.014 s | 18.5 MiB | 616674 |
| gskinnerTeam/flutter-wonderous-app | dart | medium | medium | 23407 | 0.022 s | 28.7 MiB | 1077501 |
| bp74/StageXL | dart | medium | medium | 17524 | 0.020 s | 23.4 MiB | 895948 |
| gokadzev/Musify | dart | medium | medium | 39949 | 0.033 s | 40.1 MiB | 1205628 |
| mirarr-app/mirarr | dart | medium | medium | 28302 | 0.024 s | 30.2 MiB | 1161789 |
| guilherme-v/flutter-clean-architecture-example | dart | small | small | 3020 | 0.012 s | 13.6 MiB | 258059 |
| GitJournal/GitJournal | dart | medium | medium | 28316 | 0.041 s | 49.6 MiB | 688000 |
| YuanDevTeam/OneXray | dart | large | large | 67241 | 0.081 s | 100.8 MiB | 828781 |
| sass/dart-sass | dart | medium | medium | 40673 | 0.068 s | 73.6 MiB | 594916 |
| avdept/JellyBoxPlayer | dart | large | large | 86644 | 0.177 s | 106.9 MiB | 489406 |
| TheAlphamerc/flutter_twitter_clone | dart | medium | medium | 13582 | 0.014 s | 17.6 MiB | 989395 |
| ryanheise/audio_service | dart | small | small | 5891 | 0.018 s | 16.0 MiB | 330710 |
| bostrot/wslmanager | dart | large | large | 56761 | 0.070 s | 71.8 MiB | 814909 |
| xuelongqy/flutter_easy_refresh | dart | medium | medium | 17664 | 0.035 s | 29.5 MiB | 509627 |
| Sky24n/GreenTravel | dart | small | small | 2339 | 0.009 s | 12.3 MiB | 274840 |
| isar/isar | dart | medium | medium | 10399 | 0.043 s | 42.8 MiB | 239484 |
| dart-lang/build | dart | medium | medium | 40436 | 0.113 s | 97.3 MiB | 357514 |
| akaMrNagar/Mindful | dart | large | large | 50358 | 0.062 s | 49.1 MiB | 815970 |
| gskinnerTeam/flutter-folio | dart | medium | medium | 11083 | 0.021 s | 17.7 MiB | 537415 |
| tekartik/sembast.dart | dart | medium | medium | 11395 | 0.027 s | 30.5 MiB | 423283 |
| pichillilorenzo/flutter_inappwebview | dart | large | large | 109308 | 0.213 s | 144.3 MiB | 514179 |
| cddqssc/Caption-Trans | dart | small | small | 8250 | 0.014 s | 16.8 MiB | 590534 |
| HTWMedia/HTV | dart | small | small | 5686 | 0.011 s | 14.4 MiB | 495240 |
| roughike/inKino | dart | small | small | 5042 | 0.013 s | 15.2 MiB | 380660 |
| Tarikul711/flutter-ecommerce | dart | small | small | 2290 | 0.007 s | 12.3 MiB | 305459 |
| best-flutter/flutter_swiper | dart | small | small | 2653 | 0.009 s | 12.8 MiB | 300825 |
| Tkko/Flutter_Pinput | dart | small | small | 3634 | 0.013 s | 16.8 MiB | 289031 |
| GhostenEditor/Ghosten-Player | dart | medium | medium | 31040 | 0.027 s | 32.8 MiB | 1158137 |
| ReactiveX/rxdart | dart | small | small | 6582 | 0.026 s | 29.1 MiB | 256662 |
| kangpeiqin/bilivideo_down | dart | small | small | 2947 | 0.007 s | 12.0 MiB | 397409 |
| Hyper-Beast/BiliTV | dart | medium | medium | 17090 | 0.015 s | 19.8 MiB | 1105988 |
| GimelStudio/GimelStudio | dart | small | small | 8142 | 0.016 s | 17.1 MiB | 494716 |
| memex-lab/memex | dart | large | large | 132941 | 0.127 s | 126.4 MiB | 1049068 |
| simolus3/drift | dart | large | large | 93158 | 0.175 s | 140.1 MiB | 533797 |
| iebb/mithka | dart | large | large | 301912 | 0.160 s | 201.4 MiB | 1883108 |
| breeze-project-org/Breeze | dart | large | large | 84508 | 0.180 s | 136.2 MiB | 469083 |
| open-mmlab/mmsegmentation | python | large | large | 62867 | 0.050 s | 60.1 MiB | 1249062 |
| google-deepmind/sonnet | python | small | small | 9251 | 0.016 s | 23.7 MiB | 579681 |
| ruotianluo/self-critical.pytorch | python | small | small | 6130 | 0.056 s | 24.4 MiB | 109625 |
| huggingface/accelerate | python | medium | medium | 34480 | 0.031 s | 40.0 MiB | 1113235 |
| Ekultek/Zeus-Scanner | python | small | small | 5714 | 0.008 s | 15.0 MiB | 680822 |
| awslabs/mcp | python | large | large | 272427 | 0.422 s | 377.3 MiB | 645233 |
| baidu/DDParser | python | small | small | 8689 | 0.010 s | 18.6 MiB | 851352 |
| yt-dlp/yt-dlp | python | large | large | 201346 | 0.090 s | 134.4 MiB | 2232723 |
| anthropics/skills | python | medium | medium | 17061 | 0.027 s | 30.9 MiB | 630182 |
| scofield7419/Video-of-Thought | python | small | small | 7538 | 0.014 s | 19.2 MiB | 558298 |
| microsoft/markitdown | python | small | small | 7117 | 0.013 s | 18.4 MiB | 557531 |
| keras-team/keras-hub | python | large | large | 213794 | 0.112 s | 157.8 MiB | 1916791 |
| boto/boto3 | python | small | small | 6820 | 0.014 s | 20.5 MiB | 480259 |
| MichalGeyer/plug-and-play | python | small | small | 8194 | 0.011 s | 18.7 MiB | 763470 |
| paramiko/paramiko | python | medium | medium | 15278 | 0.013 s | 18.4 MiB | 1134638 |
| AUTOMATIC1111/stable-diffusion-webui | python | medium | medium | 33074 | 0.028 s | 45.8 MiB | 1170652 |
| dflook/terraform-github-actions | python | small | small | 6828 | 0.015 s | 17.5 MiB | 455027 |
| nextlevelbuilder/ui-ux-pro-max-skill | python | medium | medium | 24510 | 0.107 s | 64.9 MiB | 229660 |
| simpleai-team/simpleai | python | small | small | 3118 | 0.042 s | 24.9 MiB | 73664 |
| Graphify-Labs/graphify | python | large | large | 91932 | 0.140 s | 158.5 MiB | 658695 |
| github/spec-kit | python | large | large | 75095 | 0.151 s | 147.8 MiB | 497289 |
| darknessomi/musicbox | python | small | small | 6772 | 0.017 s | 16.0 MiB | 405607 |
| otto-torino/django-baton | python | small | small | 3093 | 0.264 s | 41.1 MiB | 11706 |
| langchain-ai/langchain | python | large | large | 205996 | 0.170 s | 179.3 MiB | 1208867 |
| piglei/ai-vocabulary-builder | python | small | small | 2172 | 0.011 s | 14.2 MiB | 189131 |
| Comfy-Org/ComfyUI | python | large | large | 256581 | 0.193 s | 247.5 MiB | 1330153 |
| pymc-devs/pymc | python | large | large | 51954 | 0.043 s | 65.1 MiB | 1194353 |
| ADLab-AutoDrive/BEVFusion | python | large | large | 109345 | 0.079 s | 99.3 MiB | 1386092 |
| HKUDS/AutoAgent | python | medium | medium | 13675 | 0.019 s | 23.8 MiB | 714633 |
| sehmaschine/django-filebrowser | python | small | small | 2586 | 0.012 s | 14.7 MiB | 213114 |
| ytdl-org/youtube-dl | python | large | large | 137578 | 0.061 s | 86.2 MiB | 2248810 |
| falconry/falcon | python | medium | medium | 26799 | 0.026 s | 35.5 MiB | 1035073 |
| browser-use/browser-use | python | medium | medium | 14734 | 0.029 s | 35.8 MiB | 507158 |
| tobymao/sqlglot | python | large | large | 72710 | 0.136 s | 145.0 MiB | 535840 |
| JesusFreke/lalboard | python | small | small | 4108 | 0.015 s | 13.6 MiB | 278391 |
| concept-graphs/concept-graphs | python | small | small | 8183 | 0.011 s | 15.8 MiB | 739077 |
| jiaaro/pydub | python | small | small | 2555 | 0.010 s | 12.1 MiB | 264455 |
| Panniantong/Agent-Reach | python | small | small | 8000 | 0.013 s | 21.8 MiB | 598562 |
| poljar/weechat-matrix | python | small | small | 8270 | 0.008 s | 14.8 MiB | 999044 |
| openai/whisper | python | small | small | 3257 | 0.007 s | 12.5 MiB | 486904 |
| harlanhong/CVPR2022-DaGAN | python | small | small | 6376 | 0.010 s | 17.9 MiB | 657625 |
| D4Vinci/Scrapling | python | medium | medium | 14643 | 0.021 s | 35.1 MiB | 694697 |
| Jakeschincariol/day-trader-skill | python | small | small | 7520 | 0.011 s | 18.7 MiB | 665676 |
| fastapi/fastapi | python | medium | medium | 31370 | 0.076 s | 88.5 MiB | 413981 |
| meituan-longcat/LongCat-Video | python | medium | medium | 10988 | 0.012 s | 20.2 MiB | 953054 |
| gcovr/gcovr | python | medium | medium | 15485 | 0.150 s | 227.0 MiB | 103125 |
| py2exe/py2exe | python | small | small | 3360 | 0.008 s | 12.6 MiB | 399048 |
| dataabc/weiboSpider | python | small | small | 2038 | 0.007 s | 11.0 MiB | 286494 |
| 51bitquant/binance_grid_trader | python | small | small | 6135 | 0.009 s | 14.5 MiB | 689720 |
| nvbn/thefuck | python | small | small | 5066 | 0.014 s | 18.7 MiB | 356879 |
| lovit/soynlp | python | small | small | 5991 | 0.008 s | 15.0 MiB | 719208 |
| xonsh/xonsh | python | large | large | 56432 | 0.081 s | 76.8 MiB | 694941 |
| 3b1b/manim | python | medium | medium | 21968 | 0.013 s | 22.1 MiB | 1627510 |
| odysseus-dev/odysseus | python | large | large | 244931 | 1.703 s | 657.0 MiB | 143810 |
| domlysz/BlenderGIS | python | medium | medium | 27046 | 0.015 s | 27.5 MiB | 1747035 |
| VoltaML/voltaML-fast-stable-diffusion | python | medium | medium | 24640 | 0.072 s | 89.4 MiB | 343449 |
| taehoonlee/tensornets | python | medium | medium | 12161 | 0.011 s | 21.6 MiB | 1057950 |
| aliyun/aliyun-oss-python-sdk | python | medium | medium | 14582 | 0.021 s | 27.2 MiB | 707876 |
| unclecode/crawl4ai | python | large | large | 67679 | 0.079 s | 82.4 MiB | 856690 |
| 666ghj/MiroFish | python | medium | medium | 21160 | 0.060 s | 28.9 MiB | 350577 |
| kartograph/kartograph.py | python | small | small | 3909 | 0.008 s | 12.8 MiB | 484259 |
| PeterL1n/RobustVideoMatting | python | small | small | 2784 | 0.016 s | 12.7 MiB | 172357 |
| fportantier/habu | python | small | small | 5945 | 0.010 s | 15.3 MiB | 614319 |
| platformio/platformio-core | python | medium | medium | 22152 | 0.018 s | 22.0 MiB | 1261064 |
| superdesigndev/treg | python | large | large | 133225 | 0.184 s | 229.2 MiB | 723991 |
| pwr-Solaar/Solaar | python | medium | medium | 31887 | 0.026 s | 39.1 MiB | 1248995 |
| kennbroorg/iKy | python | medium | medium | 13801 | 0.020 s | 27.8 MiB | 700982 |
| abi/screenshot-to-code | python | medium | medium | 11777 | 0.021 s | 29.9 MiB | 565133 |
| conan-io/conan | python | large | large | 51375 | 0.070 s | 70.7 MiB | 733814 |
| runesleo/x-reader | python | medium | medium | 11368 | 0.019 s | 20.2 MiB | 613079 |
| OpenBMB/VisRAG | python | large | large | 87412 | 0.055 s | 90.4 MiB | 1601056 |
| autonomousvision/stylegan-xl | python | medium | medium | 12009 | 0.012 s | 20.0 MiB | 985361 |
| usestrix/strix | python | medium | medium | 39946 | 0.286 s | 99.2 MiB | 139636 |
| RecursiveMAS/RecursiveMAS | python | medium | medium | 14723 | 0.017 s | 23.2 MiB | 874026 |
| saulpw/visidata | python | medium | medium | 33135 | 0.025 s | 37.0 MiB | 1320159 |
| hiyouga/LlamaFactory | python | medium | medium | 42248 | 0.036 s | 47.7 MiB | 1186034 |
| tensorflow/transform | python | medium | medium | 23648 | 0.029 s | 36.9 MiB | 819469 |
| ScottSloan/Bili23-Downloader | python | large | large | 53373 | 0.025 s | 27.9 MiB | 2138252 |
| oumi-ai/oumi | python | large | large | 79380 | 0.065 s | 87.4 MiB | 1227733 |
| cv-cat/XHS_ALL_IN_ONE | python | medium | medium | 17832 | 0.033 s | 38.3 MiB | 534757 |
| Alishahryar1/free-claude-code | python | large | large | 79409 | 0.104 s | 159.2 MiB | 766513 |
| asgeirtj/system_prompts_leaks | python | medium | medium | 32579 | 0.068 s | 53.5 MiB | 479607 |
| angr/angr | python | large | large | 278534 | 0.344 s | 304.5 MiB | 810209 |
| binary-husky/gpt_academic | python | medium | medium | 49008 | 0.129 s | 62.2 MiB | 380487 |
| spyder-ide/spyder | python | large | large | 160228 | 2.305 s | 836.3 MiB | 69528 |
| ansible/ansible | python | large | large | 105271 | 0.157 s | 111.2 MiB | 668732 |
| tox-dev/filelock | python | medium | medium | 14098 | 0.032 s | 33.3 MiB | 444514 |
| FoundationAgents/MetaGPT | python | large | large | 54195 | 0.053 s | 51.0 MiB | 1028466 |
| mem0ai/mem0 | python | large | large | 66570 | 0.111 s | 123.1 MiB | 600601 |
| HypothesisWorks/hypothesis | python | medium | medium | 37505 | 0.055 s | 69.7 MiB | 684397 |
| Kuaishou-OneRec/OpenOneRec | python | large | large | 141326 | 0.234 s | 213.3 MiB | 603160 |
| scikit-hep/awkward | python | large | large | 101342 | 0.194 s | 235.5 MiB | 523078 |
| MemPalace/mempalace | python | large | large | 84308 | 0.120 s | 146.6 MiB | 699851 |
| kivy/python-for-android | python | medium | medium | 14924 | 0.035 s | 21.7 MiB | 432138 |
| exo-explore/exo | python | large | large | 53116 | 0.086 s | 91.1 MiB | 619772 |
| ashawkey/stable-dreamfusion | python | medium | medium | 16497 | 0.026 s | 29.5 MiB | 640856 |
| fal-ai/fal | python | medium | medium | 37140 | 0.032 s | 37.5 MiB | 1150486 |
| wshobson/agents | python | medium | medium | 10398 | 0.037 s | 25.9 MiB | 279948 |
| apple-aiml-research/ml-ferret | python | medium | medium | 12013 | 0.017 s | 29.1 MiB | 709031 |
| LAION-AI/Open-Assistant | python | medium | medium | 36814 | 0.045 s | 54.8 MiB | 811218 |
| miniflux/v2 | go | medium | medium | 36633 | 0.056 s | 67.2 MiB | 655385 |
| NyaaPantsu/nyaa | go | medium | medium | 12014 | 0.130 s | 50.4 MiB | 92210 |
| ollama/ollama | go | large | large | 150969 | 0.189 s | 262.9 MiB | 799695 |
| anchore/syft | go | large | large | 73875 | 0.131 s | 142.0 MiB | 562582 |
| michaelsauter/crane | go | small | small | 3591 | 0.009 s | 14.2 MiB | 386539 |
| lib/pq | go | small | small | 7596 | 0.014 s | 23.1 MiB | 548897 |
| piotrnar/gocoin | go | large | large | 52453 | 0.231 s | 191.9 MiB | 226615 |
| ThreeDotsLabs/watermill | go | medium | medium | 14471 | 0.025 s | 32.7 MiB | 576998 |
| JuliusBrussee/caveman | go | large | large | 86647 | 0.155 s | 232.7 MiB | 558222 |
| gruntwork-io/terragrunt | go | large | large | 127399 | 0.257 s | 288.0 MiB | 495101 |
| faceair/clash-speedtest | go | small | small | 2703 | 0.009 s | 13.2 MiB | 315809 |
| google/go-cloud | go | medium | medium | 32581 | 0.040 s | 51.1 MiB | 812617 |
| safebucket/safebucket | go | medium | medium | 21214 | 0.045 s | 51.6 MiB | 473840 |
| fatedier/frp | go | medium | medium | 35256 | 0.039 s | 51.8 MiB | 898580 |
| gorse-io/gorse | go | medium | medium | 29787 | 0.047 s | 57.2 MiB | 640348 |
| samber/oops | go | small | small | 2233 | 0.011 s | 15.1 MiB | 196666 |
| syncthing/syncthing | go | large | large | 52846 | 0.067 s | 107.4 MiB | 792521 |
| etcd-io/bbolt | go | small | small | 8020 | 0.017 s | 27.6 MiB | 470380 |
| aarzilli/nucular | go | medium | medium | 15257 | 0.019 s | 22.4 MiB | 790397 |
| gohugoio/hugo | go | large | large | 92681 | 0.147 s | 119.9 MiB | 630801 |
| SpecterOps/AzureHound | go | medium | medium | 16036 | 0.032 s | 30.0 MiB | 499310 |
| gin-gonic/gin | go | small | small | 5364 | 0.018 s | 26.0 MiB | 290732 |
| gomodule/redigo | go | small | small | 2840 | 0.013 s | 14.4 MiB | 226274 |
| junegunn/fzf | go | medium | medium | 22956 | 0.026 s | 32.8 MiB | 873135 |
| tmc/langchaingo | go | medium | medium | 44487 | 0.058 s | 74.2 MiB | 773404 |
| reviewdog/reviewdog | go | small | small | 8072 | 0.018 s | 24.1 MiB | 459355 |
| element-hq/dendrite | go | large | large | 86596 | 0.104 s | 102.3 MiB | 835892 |
| netdata/netdata | go | large | large | 448018 | 1.034 s | 841.7 MiB | 433226 |
| tidwall/tile38 | go | medium | medium | 22106 | 0.023 s | 30.6 MiB | 981996 |
| caddyserver/caddy | go | large | large | 50918 | 0.057 s | 75.7 MiB | 886517 |
| cloudnative-pg/cloudnative-pg | go | large | large | 73516 | 0.108 s | 139.8 MiB | 682516 |
| failsafe-security/artex | go | large | large | 53230 | 0.072 s | 106.2 MiB | 737497 |
| nektos/act | go | medium | medium | 15602 | 0.033 s | 34.7 MiB | 479675 |
| real-web-world/hh-lol-prophet | go | small | small | 3995 | 0.008 s | 12.2 MiB | 508828 |
| prometheus/prometheus | go | large | large | 120405 | 0.220 s | 272.6 MiB | 547808 |
| gokcehan/lf | go | medium | medium | 10456 | 0.015 s | 19.5 MiB | 718015 |
| gotomicro/ego | go | medium | medium | 11757 | 0.021 s | 25.2 MiB | 549648 |
| traefik/traefik | go | large | large | 56672 | 0.226 s | 250.6 MiB | 250551 |
| goksan/statusnook | go | medium | medium | 17108 | 0.022 s | 26.2 MiB | 765658 |
| usememos/memos | go | medium | medium | 47702 | 0.152 s | 179.8 MiB | 314421 |
| flannel-io/flannel | go | medium | medium | 10364 | 0.015 s | 22.1 MiB | 710100 |
| v2fly/geoip | go | small | small | 2468 | 0.008 s | 12.3 MiB | 306259 |
| rclone/rclone | go | large | large | 199125 | 0.201 s | 215.9 MiB | 992665 |
| sosedoff/pgweb | go | small | small | 3504 | 0.292 s | 47.0 MiB | 12016 |
| qifengzhang007/GinSkeleton | go | small | small | 4914 | 0.020 s | 25.1 MiB | 246671 |
| router-for-me/CLIProxyAPI | go | large | large | 332082 | 0.639 s | 728.0 MiB | 519528 |
| go-gitea/gitea | go | large | large | 262121 | 0.339 s | 317.5 MiB | 772819 |
| hybridgroup/gobot | go | large | large | 54354 | 0.066 s | 68.9 MiB | 820966 |
| multica-ai/multica | go | large | large | 290550 | 0.854 s | 886.8 MiB | 340082 |
| alibaba/open-code-review | go | medium | medium | 37725 | 0.124 s | 134.0 MiB | 303640 |
| goplus/xgo | go | medium | medium | 37665 | 0.061 s | 46.4 MiB | 618238 |
| netxfly/sec-dev-in-action-src | go | medium | medium | 13151 | 0.883 s | 182.3 MiB | 14900 |
| wagoodman/dive | go | small | small | 8289 | 0.015 s | 22.2 MiB | 561639 |
| certimate-go/certimate | go | large | large | 88718 | 0.160 s | 142.0 MiB | 553848 |
| etcd-io/etcd | go | large | large | 76188 | 0.131 s | 133.5 MiB | 581948 |
| QuantumNous/new-api | go | large | large | 162009 | 0.316 s | 300.9 MiB | 513196 |
| ethereum/go-ethereum | go | large | large | 184759 | 2.287 s | 294.9 MiB | 80770 |
| kubernetes-sigs/kubebuilder | go | medium | medium | 34794 | 0.068 s | 80.5 MiB | 509845 |
| prometheus/statsd_exporter | go | small | small | 2987 | 0.013 s | 18.0 MiB | 234392 |
| MHSanaei/3x-ui | go | large | large | 96257 | 0.212 s | 235.5 MiB | 454779 |
| runatlantis/atlantis | go | medium | medium | 37686 | 0.273 s | 129.7 MiB | 137925 |
| mudler/LocalRecall | go | small | small | 7873 | 0.015 s | 24.6 MiB | 525746 |
| bitnami/sealed-secrets | go | small | small | 2947 | 0.013 s | 19.9 MiB | 219979 |
| AlistGo/alist | go | large | large | 100905 | 0.103 s | 96.0 MiB | 981358 |
| google/pprof | go | medium | medium | 12913 | 0.018 s | 29.6 MiB | 706624 |
| sijms/go-ora | go | large | large | 242193 | 1.028 s | 1547.3 MiB | 235536 |
| hashicorp/terraform | go | large | large | 182287 | 0.754 s | 414.4 MiB | 241668 |
| gtsteffaniak/filebrowser | go | large | large | 72016 | 3.326 s | 193.2 MiB | 21651 |
| bqlpfy/flux-panel | go | large | large | 52230 | 0.074 s | 68.1 MiB | 702712 |
| gogs/gogs | go | large | large | 60526 | 0.252 s | 145.2 MiB | 240031 |
| quexten/goldwarden | go | small | small | 8899 | 0.030 s | 17.9 MiB | 297834 |
| v2ray/v2ray-core | go | medium | medium | 30798 | 0.083 s | 73.8 MiB | 371910 |
| mark3labs/mcp-go | go | medium | medium | 26116 | 0.097 s | 80.8 MiB | 268121 |
| twpayne/go-geom | go | small | small | 7119 | 0.036 s | 21.9 MiB | 196477 |
| mvdan/sh | go | medium | medium | 19616 | 0.028 s | 34.1 MiB | 698091 |
| charmbracelet/bubbletea | go | small | small | 9634 | 0.013 s | 17.1 MiB | 759213 |
| spf13/cobra | go | small | small | 5165 | 0.014 s | 17.9 MiB | 367931 |
| hashicorp/raft | go | small | small | 8243 | 0.016 s | 22.2 MiB | 525036 |
| rcrowley/go-tigertonic | go | small | small | 2117 | 0.009 s | 14.7 MiB | 235891 |
| danielmiessler/Fabric | go | medium | medium | 21384 | 0.038 s | 41.8 MiB | 568944 |
| kubernetes-sigs/external-dns | go | medium | medium | 29680 | 0.070 s | 111.3 MiB | 426964 |
| redcode-labs/Coldfire | go | small | small | 2059 | 0.006 s | 11.1 MiB | 339685 |
| yliu7949/KouShare-dl | go | small | small | 3562 | 0.008 s | 12.7 MiB | 468718 |
| smallstep/certificates | go | medium | medium | 39381 | 0.108 s | 128.8 MiB | 364053 |
| schollz/croc | go | medium | medium | 28555 | 0.041 s | 53.4 MiB | 696247 |
| dinedal/textql | go | small | small | 4194 | 0.009 s | 13.4 MiB | 477572 |
| onsi/ginkgo | go | medium | medium | 18114 | 0.039 s | 52.2 MiB | 463911 |
| itzg/mc-router | go | small | small | 6165 | 0.012 s | 18.5 MiB | 519386 |
| charmbracelet/bubbles | go | small | small | 7333 | 0.014 s | 18.3 MiB | 512769 |
| vishen/go-chromecast | go | small | small | 5089 | 0.010 s | 15.0 MiB | 531664 |
| teamhanko/hanko | go | medium | medium | 31304 | 0.050 s | 60.4 MiB | 626770 |
| zombiezen/go-sqlite | go | small | small | 6623 | 0.012 s | 17.4 MiB | 548640 |
| gofiber/fiber | go | medium | medium | 40395 | 0.068 s | 96.5 MiB | 590938 |
| evilmartians/lefthook | go | small | small | 7957 | 0.016 s | 22.8 MiB | 505269 |
| go-gorm/gorm | go | medium | medium | 12497 | 0.029 s | 42.1 MiB | 436590 |
| google/badwolf | go | medium | medium | 12683 | 0.021 s | 28.0 MiB | 597003 |
| securego/gosec | go | medium | medium | 37606 | 0.029 s | 41.1 MiB | 1277530 |
| HoudiniGraphql/houdini | go | medium | medium | 29044 | 0.059 s | 67.0 MiB | 491753 |
| GoAdminGroup/go-admin | go | medium | medium | 37153 | 0.270 s | 102.5 MiB | 137608 |
| docker/compose | go | medium | medium | 31304 | 0.052 s | 71.2 MiB | 596915 |
| pgmq/pgmq | sql | medium | medium | 10854 | 0.049 s | 55.8 MiB | 221573 |
| oracle-samples/db-sample-schemas | sql | large | large | 110419 | 0.237 s | 334.4 MiB | 465556 |
| BrentOzarULTD/SQL-Server-First-Responder-Kit | sql | large | large | 137263 | 0.237 s | 516.5 MiB | 579343 |
| olahallengren/sql-server-maintenance-solution | sql | medium | medium | 20808 | 0.060 s | 119.3 MiB | 343954 |
| smpetersgithub/AdvancedSQLPuzzles | sql | medium | medium | 11192 | 0.033 s | 34.2 MiB | 343772 |
| chinnonsantos/sql-paises-estados-cidades | sql | medium | medium | 18097 | 0.084 s | 198.1 MiB | 215136 |
| openmaptiles/openmaptiles | sql | medium | medium | 10411 | 0.021 s | 40.8 MiB | 505045 |
| pgpartman/pg_partman | sql | large | large | 156326 | 0.279 s | 310.7 MiB | 560226 |
| lerocha/chinook-database | sql | large | large | 173602 | 0.222 s | 723.0 MiB | 782800 |
| rin-nas/postgresql-patterns-library | sql | medium | medium | 12411 | 0.015 s | 26.7 MiB | 805898 |
| postgis/postgis | sql | medium | medium | 29736 | 0.143 s | 219.6 MiB | 207265 |
| darold/pgFormatter | sql | large | large | 310653 | 0.585 s | 544.4 MiB | 531308 |
| NikolayS/PgQue | sql | medium | medium | 34478 | 0.096 s | 67.2 MiB | 360148 |
| tanelpoder/tpt-oracle | sql | large | large | 100830 | 0.427 s | 793.6 MiB | 236349 |
| erikdarlingdata/DarlingData | sql | large | large | 145386 | 0.208 s | 383.5 MiB | 697852 |
| NixOS/hydra | sql | medium | medium | 38904 | 0.253 s | 131.1 MiB | 153864 |
| amachanic/sp_whoisactive | sql | medium | medium | 14923 | 0.031 s | 93.8 MiB | 476785 |
| microsoft/fhir-server | sql | large | large | 335344 | 0.828 s | 752.2 MiB | 404904 |
| cahyadsn/wilayah | sql | large | large | 509905 | 0.450 s | 1292.0 MiB | 1132548 |
| utPLSQL/utPLSQL | sql | small | small | 2769 | 0.040 s | 17.5 MiB | 69127 |
| NikolayS/postgres_dba | sql | small | small | 2900 | 0.011 s | 22.4 MiB | 261789 |
| trickerer/Trinity-Bots | sql | medium | medium | 28859 | 0.111 s | 200.4 MiB | 260443 |
| theory/pgtap | sql | small | small | 4990 | 0.122 s | 83.8 MiB | 41018 |
| starkfell/100DaysOfIaC | sql | small | small | 5460 | 0.025 s | 56.5 MiB | 222584 |
| aquametalabs/aquameta | sql | small | small | 4742 | 0.014 s | 28.7 MiB | 340977 |
| jOOQ/sakila | sql | large | large | 928489 | 3.409 s | 6202.2 MiB | 272331 |
| microsoft/Windows-appsample-customers-orders-database | sql | medium | medium | 16236 | 0.051 s | 81.3 MiB | 316032 |
| dbkangaroo/kangaroo | sql | large | large | 141672 | 2.765 s | 1499.7 MiB | 51234 |
| mqttsnet/thinglinks | sql | medium | medium | 11692 | 1.309 s | 503.1 MiB | 8932 |
| marcingminski/sqlwatch | sql | medium | medium | 14828 | 0.022 s | 29.7 MiB | 683128 |
| lorint/AdventureWorks-for-Postgres | sql | small | small | 2732 | 0.015 s | 30.4 MiB | 183473 |
| 3dcitydb/3dcitydb | sql | small | small | 2899 | 0.028 s | 22.0 MiB | 102149 |
| geocompass/pg-coordtransform | sql | small | small | 2117 | 0.025 s | 15.1 MiB | 84575 |
| tSQLt-org/tSQLt | sql | medium | medium | 24792 | 0.036 s | 60.7 MiB | 698152 |
| pljson/pljson | sql | small | small | 8422 | 0.031 s | 33.8 MiB | 273592 |
| andrelugomes/digital-innovation-one | sql | medium | medium | 11873 | 0.016 s | 20.2 MiB | 765366 |
| Abstrct/Schemaverse | sql | small | small | 9141 | 0.179 s | 64.3 MiB | 51210 |
| basedosdados/sdk | sql | medium | medium | 19773 | 0.045 s | 45.1 MiB | 441828 |
| pgpointcloud/pointcloud | sql | medium | medium | 40779 | 0.558 s | 1128.0 MiB | 73085 |
| pgq/pgq | sql | small | small | 3223 | 0.010 s | 20.2 MiB | 307670 |
| pgMemento/pgMemento | sql | small | small | 6727 | 0.013 s | 27.4 MiB | 503796 |
| siqichen-usc/LeetCode-SQL-Summary | sql | small | small | 4664 | 0.015 s | 21.5 MiB | 317577 |
| bnagy/cgasm | sql | large | large | 53520 | 0.026 s | 46.8 MiB | 2092481 |
| postgis/h3-pg | sql | small | small | 5558 | 0.017 s | 33.1 MiB | 326561 |
| czwbig/Tmall_JavaEE | sql | medium | medium | 29551 | 0.108 s | 248.3 MiB | 273973 |
| Hameds/IranCountryDivisions | sql | large | large | 1047837 | 1.707 s | 6153.7 MiB | 613722 |
| powa-team/pg_qualstats | sql | small | small | 3342 | 0.011 s | 25.2 MiB | 296352 |
| MontageD/nuxt-maopingshou | sql | small | small | 6565 | 0.049 s | 79.4 MiB | 132860 |
| babelfish-for-postgresql/babelfish_extensions | sql | large | large | 178071 | 0.742 s | 661.3 MiB | 240062 |
| xocolatl/periods | sql | small | small | 9680 | 0.019 s | 40.8 MiB | 522094 |
| DavidSchanzer/Sql-Server-DBA-Toolbox | sql | medium | medium | 21541 | 0.026 s | 70.3 MiB | 832486 |
| oraclebase/dba | sql | small | small | 7940 | 0.015 s | 22.2 MiB | 541761 |
| Dogkann/sql-calisma-ornekleri | sql | small | small | 9401 | 0.028 s | 60.3 MiB | 336795 |
| pgflow-dev/pgflow | sql | medium | medium | 20392 | 0.078 s | 88.5 MiB | 261483 |
| microsoft/Azure_Synapse_Toolbox | sql | small | small | 3543 | 0.011 s | 23.1 MiB | 312107 |
| supabase/splinter | sql | small | small | 4200 | 0.046 s | 38.6 MiB | 90930 |
| OHDSI/Vocabulary-v5.0 | sql | large | large | 157440 | 0.285 s | 365.9 MiB | 552209 |
| hasura/graphql-bench | sql | medium | medium | 39402 | 0.341 s | 725.5 MiB | 115571 |
| pgspider/sqlite_fdw | sql | large | large | 75081 | 0.282 s | 422.9 MiB | 266559 |
| drobcosta/digital_innovation_one | sql | small | small | 4057 | 0.049 s | 98.9 MiB | 82869 |
| vibhorkum/pg_background | sql | small | small | 6064 | 0.064 s | 30.1 MiB | 95302 |
| crtsh/certwatch_db | sql | small | small | 4476 | 0.022 s | 34.4 MiB | 202830 |
| NikolayS/pg_ash | sql | medium | medium | 22488 | 0.045 s | 65.9 MiB | 501997 |
| ether-camp/ethereum-harmony | sql | large | large | 143336 | 0.194 s | 443.0 MiB | 738992 |
| supabase-community/supabase-graphql-example | sql | small | small | 2805 | 0.015 s | 26.4 MiB | 185426 |
| wuchong/flink-sql-demo | sql | small | small | 5017 | 0.011 s | 27.2 MiB | 443022 |
| TexanInParis/Effective-SQL | sql | large | large | 110136 | 1.456 s | 3037.5 MiB | 75652 |
| pgspider/parquet_s3_fdw | sql | medium | medium | 27272 | 0.166 s | 235.9 MiB | 164218 |
| sivers/sivers | sql | small | small | 5372 | 0.033 s | 35.8 MiB | 163732 |
| jeesun/oauthserver | sql | large | large | 242903 | 1.050 s | 2636.0 MiB | 231369 |
| rrg92/sqlserver-lib | sql | small | small | 8326 | 0.017 s | 24.5 MiB | 480159 |
| cseagle/fREedom | sql | small | small | 3477 | 0.017 s | 27.6 MiB | 199794 |
| stac-utils/pgstac | sql | large | large | 235203 | 0.346 s | 329.3 MiB | 679016 |
| yudaocode/yudao-boot-mini | sql | large | large | 58668 | 0.984 s | 2845.8 MiB | 59634 |
| orbisgis/h2gis | sql | small | small | 8342 | 0.129 s | 231.9 MiB | 64805 |
| journeyapps/node-sqlcipher | sql | medium | medium | 10003 | 0.066 s | 165.0 MiB | 150749 |
| czwbig/Tmall_SSM | sql | medium | medium | 14694 | 0.150 s | 247.9 MiB | 98236 |
| deajan/osync | shell | medium | medium | 18782 | 0.024 s | 41.8 MiB | 786921 |
| ohmyzsh/ohmyzsh | shell | medium | medium | 26488 | 0.037 s | 32.4 MiB | 724043 |
| msitarzewski/agency-agents | shell | small | small | 4429 | 0.013 s | 15.7 MiB | 342833 |
| telekom-security/tpotce | shell | small | small | 3001 | 0.022 s | 20.9 MiB | 136308 |
| nvm-sh/nvm | shell | small | small | 7190 | 0.020 s | 19.9 MiB | 366598 |
| tw93/Mole | shell | large | large | 50452 | 0.044 s | 61.4 MiB | 1154827 |
| frankbria/ralph-claude-code | shell | medium | medium | 10174 | 0.015 s | 22.0 MiB | 666303 |
| pi-hole/pi-hole | shell | small | small | 4867 | 0.012 s | 21.7 MiB | 393293 |
| getsentry/self-hosted | shell | small | small | 2308 | 0.010 s | 14.2 MiB | 233256 |
| romkatv/powerlevel10k | shell | medium | medium | 14978 | 0.022 s | 28.3 MiB | 686229 |
| dockur/windows | shell | medium | medium | 12602 | 0.013 s | 27.5 MiB | 980828 |
| Danilop95/Proxmox-Enhanced-Configuration-Utility | shell | small | small | 5681 | 0.014 s | 17.5 MiB | 417480 |
| ublue-os/bazzite | shell | small | small | 2461 | 0.017 s | 15.3 MiB | 144551 |
| acmesh-official/acme.sh | shell | large | large | 52037 | 0.030 s | 35.5 MiB | 1761461 |
| omacom/omarchy | shell | medium | medium | 10372 | 0.164 s | 78.6 MiB | 63179 |
| testssl/testssl.sh | shell | medium | medium | 23746 | 0.051 s | 39.5 MiB | 465287 |
| kunchenguid/firstmate | shell | large | large | 103158 | 0.182 s | 169.0 MiB | 568309 |
| RROrg/rr | shell | small | small | 6394 | 0.019 s | 22.3 MiB | 345481 |
| community-scripts/ProxmoxVE | shell | large | large | 110490 | 0.050 s | 42.2 MiB | 2213772 |
| conversun/fnos-apps | shell | medium | medium | 15578 | 0.056 s | 19.5 MiB | 279843 |
| 233boy/v2ray | shell | small | small | 2757 | 0.009 s | 12.6 MiB | 296383 |
| hwdsl2/setup-ipsec-vpn | shell | small | small | 6430 | 0.010 s | 17.5 MiB | 630567 |
| xiaoyaDev/xiaoya-alist | shell | small | small | 9319 | 0.268 s | 88.9 MiB | 34733 |
| OthmanAdi/planning-with-files | shell | large | large | 56626 | 0.096 s | 84.5 MiB | 590311 |
| mbadolato/iTerm2-Color-Schemes | shell | large | large | 83337 | 0.158 s | 87.7 MiB | 526435 |
| prasanthrangan/hyprdots | shell | small | small | 3832 | 0.012 s | 14.6 MiB | 315389 |
| yuaotian/go-cursor-help | shell | small | small | 4186 | 0.011 s | 18.2 MiB | 369231 |
| HariSekhon/DevOps-Bash-tools | shell | large | large | 65117 | 0.047 s | 34.0 MiB | 1376723 |
| six2dez/reconftw | shell | medium | medium | 14298 | 0.017 s | 29.9 MiB | 825301 |
| zsh-users/zsh-syntax-highlighting | shell | small | small | 4313 | 0.012 s | 13.7 MiB | 349918 |
| mack-a/v2ray-agent | shell | medium | medium | 26985 | 0.036 s | 54.6 MiB | 746327 |
| teddysun/shadowsocks_install | shell | small | small | 3512 | 0.010 s | 14.8 MiB | 350396 |
| huifer/WellAlly-health | shell | small | small | 5098 | 0.015 s | 19.7 MiB | 349313 |
| v1s1t0r1sh3r3/airgeddon | shell | medium | medium | 30345 | 0.038 s | 44.4 MiB | 790164 |
| spaceship-prompt/spaceship-prompt | shell | small | small | 3047 | 0.010 s | 14.5 MiB | 295458 |
| grahampugh/erase-install | shell | small | small | 3946 | 0.013 s | 14.4 MiB | 314075 |
| pivpn/pivpn | shell | small | small | 5800 | 0.033 s | 16.0 MiB | 174981 |
| docker-mailserver/docker-mailserver | shell | small | small | 3805 | 0.010 s | 13.9 MiB | 379924 |
| hex/claude-council | shell | small | small | 5611 | 0.014 s | 24.2 MiB | 390420 |
| linux-surface/linux-surface | shell | small | small | 2488 | 0.009 s | 12.8 MiB | 268026 |
| kossakovsky/selfhost-ai | shell | small | small | 4950 | 0.010 s | 17.4 MiB | 489901 |
| SuperManito/LinuxMirrors | shell | medium | medium | 20653 | 0.019 s | 29.4 MiB | 1110451 |
| eylenburg/linoffice | shell | small | small | 4336 | 0.011 s | 17.7 MiB | 402887 |
| termux/termux-packages | shell | large | large | 104500 | 0.210 s | 71.8 MiB | 497753 |
| attogram/bash-screensavers | shell | small | small | 2517 | 0.007 s | 12.3 MiB | 353542 |
| ohmybash/oh-my-bash | shell | medium | medium | 22736 | 0.019 s | 25.9 MiB | 1227552 |
| z-shell/zi | shell | small | small | 9723 | 0.020 s | 28.2 MiB | 496834 |
| woniuzfb/aios | shell | large | large | 129386 | 0.165 s | 182.4 MiB | 786260 |
| zplug/zplug | shell | small | small | 4121 | 0.008 s | 12.9 MiB | 493294 |
| mishakorzik/AllHackingTools | shell | small | small | 7720 | 0.019 s | 22.1 MiB | 401905 |
| 1N3/Sn1per | shell | small | small | 7782 | 0.023 s | 28.3 MiB | 338287 |
| sorin-ionescu/prezto | shell | small | small | 2019 | 0.009 s | 12.0 MiB | 231753 |
| kaldi-asr/kaldi | shell | large | large | 298400 | 0.438 s | 408.6 MiB | 681019 |
| Bash-it/bash-it | shell | medium | medium | 16534 | 0.018 s | 20.0 MiB | 941250 |
| shibco/ableton-linux | shell | medium | medium | 35056 | 0.026 s | 36.5 MiB | 1353916 |
| bin456789/reinstall | shell | medium | medium | 11253 | 0.022 s | 31.3 MiB | 502549 |
| juewuy/ShellCrash | shell | medium | medium | 12514 | 0.020 s | 18.3 MiB | 640703 |
| google/oss-fuzz | shell | medium | medium | 29786 | 0.109 s | 77.2 MiB | 274440 |
| MariaDB/mariadb-docker | shell | medium | medium | 14149 | 0.016 s | 24.5 MiB | 900632 |
| Dicklesworthstone/claude_code_agent_farm | shell | medium | medium | 10035 | 0.010 s | 17.2 MiB | 959889 |
| wnlen/clash-for-linux | shell | medium | medium | 18472 | 0.023 s | 28.6 MiB | 808553 |
| RetroPie/RetroPie-Setup | shell | medium | medium | 25726 | 0.063 s | 33.9 MiB | 408356 |
| Gogh-Co/Gogh | shell | large | large | 52137 | 0.044 s | 35.5 MiB | 1192555 |
| armbian/build | shell | medium | medium | 26503 | 0.141 s | 43.6 MiB | 187899 |
| ChrisTitusTech/linutil | shell | medium | medium | 13361 | 0.033 s | 33.4 MiB | 408811 |
| Eric86777/vps-tcp-tune | shell | medium | medium | 23893 | 0.056 s | 36.6 MiB | 426541 |
| Aegrah/PANIX | shell | medium | medium | 15461 | 0.029 s | 24.2 MiB | 533913 |
| PeonPing/peon-ping | shell | medium | medium | 14796 | 0.026 s | 30.8 MiB | 562821 |
| akinomyoga/ble.sh | shell | large | large | 63530 | 0.058 s | 67.1 MiB | 1095530 |
| GameServerManagers/LinuxGSM | shell | medium | medium | 20397 | 0.022 s | 23.3 MiB | 936208 |
| ToyoDAdoubi/doubi | shell | medium | medium | 20546 | 0.022 s | 25.3 MiB | 934819 |
| hestiacp/hestiacp | shell | medium | medium | 16485 | 0.044 s | 52.2 MiB | 370768 |
| AryanVBW/LinuxDroid | shell | medium | medium | 17958 | 0.014 s | 17.3 MiB | 1256112 |
| nyldn/claude-octopus | shell | large | large | 76529 | 0.110 s | 100.3 MiB | 695736 |
| sno-ai/sno-station-skills | shell | medium | medium | 10149 | 0.023 s | 32.7 MiB | 439134 |
| bitnami/containers | shell | large | large | 230403 | 0.180 s | 147.6 MiB | 1278570 |
| fluffypony/dothething | shell | medium | medium | 11317 | 0.010 s | 13.3 MiB | 1144591 |
| jedi4ever/veewee | shell | medium | medium | 16531 | 0.032 s | 28.6 MiB | 520085 |
| leebaird/discover | shell | medium | medium | 25427 | 0.088 s | 45.9 MiB | 289278 |
| BrowserBox/BrowserBox | shell | medium | medium | 10110 | 0.025 s | 24.0 MiB | 399544 |
| e-m-b-a/emba | shell | medium | medium | 38773 | 0.029 s | 31.8 MiB | 1339404 |
| pexoai/pexo-skills | shell | medium | medium | 16182 | 0.017 s | 24.8 MiB | 927911 |
| kejilion/sh | shell | large | large | 217024 | 0.205 s | 261.9 MiB | 1058965 |
| SamNet-dev/MTProxyMax | shell | medium | medium | 20039 | 0.051 s | 33.9 MiB | 389943 |
| scop/bash-completion | shell | medium | medium | 25796 | 0.029 s | 28.1 MiB | 882180 |
| replicatedhq/kURL | shell | large | large | 208436 | 0.295 s | 223.3 MiB | 706326 |
| StressOzz/Zapret-Manager | shell | large | large | 156213 | 0.026 s | 49.0 MiB | 6086320 |
| bioconda/bioconda-recipes | shell | large | large | 95323 | 0.460 s | 131.3 MiB | 207432 |
| centminmod/centminmod | shell | large | large | 117059 | 0.132 s | 135.8 MiB | 887940 |
| lavabit/robox | shell | large | large | 67914 | 0.060 s | 59.7 MiB | 1131197 |
| Cloud-Wala-Banda/Labs-Solutions | shell | large | large | 55577 | 0.058 s | 51.0 MiB | 953547 |
| Dicklesworthstone/agentic_coding_flywheel_setup | shell | large | large | 123502 | 0.203 s | 221.5 MiB | 608624 |
| zoddDev/dotfiles | shell | medium | medium | 18213 | 0.031 s | 23.6 MiB | 578464 |
| Gentleman-Programming/Gentleman.Dots | shell | medium | medium | 21610 | 0.055 s | 41.2 MiB | 389880 |
| dragoonDorise/EmuDeck | shell | medium | medium | 23171 | 0.033 s | 34.2 MiB | 691790 |
| Chachamaru127/claude-code-harness | shell | medium | medium | 38205 | 0.088 s | 95.4 MiB | 434989 |
| linuxeye/lnmp | shell | medium | medium | 14935 | 0.018 s | 23.6 MiB | 837868 |
| alexbelgium/hassio-addons | shell | medium | medium | 16048 | 0.033 s | 24.8 MiB | 493310 |
| matryer/xbar-plugins | shell | medium | medium | 18045 | 0.034 s | 36.9 MiB | 528004 |
| oneinstack/oneinstack | shell | medium | medium | 19691 | 0.020 s | 25.6 MiB | 961304 |
| keystonejs/keystone | typescript-javascript | large | large | 64285 | 0.072 s | 81.5 MiB | 887629 |
| open-slide/open-slide | typescript-javascript | large | large | 125745 | 0.053 s | 99.0 MiB | 2389989 |
| usekaneo/kaneo | typescript-javascript | large | large | 252983 | 0.216 s | 239.1 MiB | 1170550 |
| vercel/next.js | typescript-javascript | large | large | 1148860 | 14.431 s | 1863.1 MiB | 79609 |
| shadcn-ui/ui | typescript-javascript | large | large | 415871 | 0.423 s | 413.6 MiB | 983078 |
| zuiidea/antd-admin | typescript-javascript | medium | medium | 10417 | 0.019 s | 26.2 MiB | 560214 |
| react/create-react-app | typescript-javascript | large | large | 56349 | 0.072 s | 117.5 MiB | 780360 |
| mui/material-ui | typescript-javascript | large | large | 577674 | 1.186 s | 446.7 MiB | 486993 |
| margelo/react-native-vision-camera | typescript-javascript | medium | medium | 12773 | 0.026 s | 28.5 MiB | 482682 |
| ChatGPTNextWeb/NextChat | typescript-javascript | medium | medium | 37605 | 0.024 s | 44.8 MiB | 1572630 |
| pmndrs/use-gesture | typescript-javascript | small | small | 5588 | 0.014 s | 18.8 MiB | 388813 |
| Ovyerus/prismaliser | typescript-javascript | small | small | 4203 | 0.368 s | 153.7 MiB | 11410 |
| meta/docusaurus | typescript-javascript | large | large | 55436 | 0.210 s | 67.8 MiB | 264120 |
| aws-amplify/amplify-js | typescript-javascript | large | large | 60232 | 0.138 s | 122.3 MiB | 436863 |
| makeplane/plane | typescript-javascript | large | large | 212939 | 0.292 s | 209.6 MiB | 729792 |
| projectstorm/react-diagrams | typescript-javascript | small | small | 8098 | 0.013 s | 18.2 MiB | 603239 |
| SyntaxUI/syntaxui | typescript-javascript | medium | medium | 10674 | 0.013 s | 18.1 MiB | 804474 |
| miurla/morphic | typescript-javascript | medium | medium | 41880 | 0.031 s | 49.8 MiB | 1340931 |
| tldraw/signia | typescript-javascript | small | small | 2556 | 0.012 s | 17.6 MiB | 222136 |
| tldraw/tldraw | typescript-javascript | large | large | 271441 | 0.263 s | 290.3 MiB | 1031424 |
| maotoumao/MusicFreeDesktop | typescript-javascript | medium | medium | 21206 | 0.020 s | 24.5 MiB | 1044847 |
| ayastreb/money-tracker | typescript-javascript | small | small | 6968 | 0.013 s | 17.0 MiB | 523998 |
| TanStack/query | typescript-javascript | large | large | 82121 | 0.236 s | 152.1 MiB | 348156 |
| webstudio-is/webstudio | typescript-javascript | large | large | 423435 | 0.420 s | 438.0 MiB | 1008625 |
| victoralvesf/aonsoku | typescript-javascript | medium | medium | 33933 | 0.050 s | 35.6 MiB | 674163 |
| fireproof-storage/fireproof | typescript-javascript | medium | medium | 33763 | 0.041 s | 54.5 MiB | 813940 |
| benawad/dogehouse | typescript-javascript | medium | medium | 34873 | 1.995 s | 180.7 MiB | 17482 |
| reactive-resume/reactive-resume | typescript-javascript | large | large | 219098 | 0.169 s | 236.0 MiB | 1298303 |
| xitanggg/open-resume | typescript-javascript | small | small | 6116 | 0.012 s | 15.1 MiB | 522107 |
| payloadcms/payload | typescript-javascript | large | large | 415874 | 2.703 s | 656.1 MiB | 153829 |
| radix-ui/themes | typescript-javascript | medium | medium | 15714 | 0.021 s | 28.2 MiB | 739336 |
| OnsenUI/OnsenUI | typescript-javascript | medium | medium | 36420 | 0.053 s | 54.8 MiB | 691663 |
| AykutSarac/jsoncrack.com | typescript-javascript | small | small | 8237 | 0.012 s | 19.4 MiB | 680006 |
| uber/react-vis | typescript-javascript | medium | medium | 18648 | 0.021 s | 27.9 MiB | 879332 |
| code-forge-io/react-router-devtools | typescript-javascript | medium | medium | 18600 | 0.027 s | 24.2 MiB | 695465 |
| prevwong/craft.js | typescript-javascript | medium | medium | 10958 | 0.216 s | 117.4 MiB | 50669 |
| chvin/react-tetris | typescript-javascript | small | small | 3010 | 0.153 s | 30.8 MiB | 19675 |
| react-cosmos/react-cosmos | typescript-javascript | medium | medium | 19848 | 0.035 s | 33.3 MiB | 568409 |
| stackworx/formik-mui | typescript-javascript | small | small | 2978 | 0.009 s | 15.0 MiB | 342834 |
| xyflow/xyflow | typescript-javascript | medium | medium | 45226 | 0.066 s | 39.2 MiB | 686566 |
| Gamote/lottie-react | typescript-javascript | small | small | 5230 | 0.015 s | 21.1 MiB | 343809 |
| omeralpi/shadcn-phone-input | typescript-javascript | small | small | 2583 | 0.017 s | 13.1 MiB | 148248 |
| react-toolbox/react-toolbox | typescript-javascript | medium | medium | 19470 | 0.021 s | 33.3 MiB | 940197 |
| garmeeh/next-seo | typescript-javascript | medium | medium | 22815 | 0.024 s | 34.3 MiB | 953351 |
| mat-sz/filedrop | typescript-javascript | small | small | 3939 | 0.009 s | 15.8 MiB | 421731 |
| markdoc/markdoc | typescript-javascript | small | small | 8194 | 0.016 s | 21.7 MiB | 515531 |
| LottieFiles/dotlottie-web | typescript-javascript | medium | medium | 17093 | 0.026 s | 38.6 MiB | 669039 |
| appbaseio/dejavu | typescript-javascript | small | small | 6905 | 0.011 s | 16.7 MiB | 610839 |
| stoatchat/for-legacy-web | typescript-javascript | medium | medium | 28511 | 0.605 s | 208.1 MiB | 47119 |
| jaredpalmer/formik | typescript-javascript | small | small | 8487 | 0.014 s | 22.3 MiB | 593528 |
| PanJiaChen/vue-element-admin | typescript-javascript | medium | medium | 10502 | 0.014 s | 17.8 MiB | 776180 |
| kiwiirc/kiwiirc | typescript-javascript | medium | medium | 15135 | 0.012 s | 22.2 MiB | 1288478 |
| bailicangdu/vue2-elm | typescript-javascript | small | small | 4236 | 0.042 s | 28.6 MiB | 101568 |
| docmirror/dev-sidecar | typescript-javascript | small | small | 8324 | 0.011 s | 20.2 MiB | 764424 |
| JakHuang/form-generator | typescript-javascript | small | small | 4247 | 7.381 s | 373.9 MiB | 575 |
| zxwk1998/vue-admin-better | typescript-javascript | small | small | 8928 | 0.021 s | 26.4 MiB | 423544 |
| Moonvy/OpenPromptStudio | typescript-javascript | small | small | 2383 | 0.009 s | 14.3 MiB | 273846 |
| vueComponent/ant-design-vue-pro | typescript-javascript | medium | medium | 11135 | 0.013 s | 18.4 MiB | 887366 |
| getgridea/gridea | typescript-javascript | small | small | 6670 | 0.013 s | 16.4 MiB | 532494 |
| woai3c/visual-drag-demo | typescript-javascript | small | small | 4345 | 0.009 s | 15.3 MiB | 494502 |
| GavinZhuLei/vue-form-making | typescript-javascript | small | small | 3404 | 1.824 s | 413.7 MiB | 1866 |
| HoshinoSuzumi/CTFever | typescript-javascript | small | small | 6228 | 0.023 s | 22.2 MiB | 274706 |
| lensh/vue-qq | typescript-javascript | small | small | 4027 | 0.018 s | 20.4 MiB | 218618 |
| elunez/eladmin-web | typescript-javascript | medium | medium | 10603 | 0.013 s | 19.3 MiB | 812130 |
| pearmini/colorfu | typescript-javascript | small | small | 3522 | 0.008 s | 13.6 MiB | 448703 |
| ymm-tech/gods-pen | typescript-javascript | medium | medium | 13203 | 0.814 s | 118.1 MiB | 16217 |
| zhengguorong/h5maker | typescript-javascript | small | small | 3131 | 0.014 s | 16.6 MiB | 216353 |
| iamdarcy/hioshop-admin | typescript-javascript | small | small | 6463 | 0.010 s | 17.2 MiB | 649181 |
| herozhou/vue-framework-wz | typescript-javascript | medium | medium | 14092 | 0.054 s | 61.8 MiB | 262654 |
| myliang/fish-ui | typescript-javascript | small | small | 5665 | 0.150 s | 62.9 MiB | 37772 |
| umicro/uView | typescript-javascript | medium | medium | 23352 | 0.019 s | 28.8 MiB | 1206037 |
| wdlhao/vue2-element-touzi-admin | typescript-javascript | small | small | 4409 | 0.009 s | 15.1 MiB | 464819 |
| alaboshu/alaweb | typescript-javascript | medium | medium | 14009 | 0.031 s | 23.3 MiB | 459085 |
| Simon-He95/markstream-vue | typescript-javascript | large | large | 170014 | 0.148 s | 149.9 MiB | 1145142 |
| chiflix/splayerx | typescript-javascript | medium | medium | 44152 | 0.030 s | 48.5 MiB | 1471173 |
| KlausSchaefers/quant-ux | typescript-javascript | large | large | 128113 | 0.067 s | 98.9 MiB | 1917329 |
| xiaozhu188/electron-vue-cloud-music | typescript-javascript | medium | medium | 13150 | 0.026 s | 19.6 MiB | 506678 |
| mainsail-crew/mainsail | typescript-javascript | medium | medium | 38999 | 0.031 s | 43.2 MiB | 1277150 |
| tuandm/laravue | typescript-javascript | medium | medium | 11048 | 1.140 s | 68.6 MiB | 9695 |
| hua1995116/musiccloudWebapp | typescript-javascript | medium | medium | 17066 | 0.051 s | 38.4 MiB | 333054 |
| vform666/variant-form | typescript-javascript | medium | medium | 12380 | 0.013 s | 19.9 MiB | 925760 |
| Exrick/xboot-front | typescript-javascript | medium | medium | 21661 | 0.020 s | 22.6 MiB | 1094529 |
| webmobiledev/vue-tradingview | typescript-javascript | medium | medium | 35288 | 0.758 s | 556.5 MiB | 46554 |
| fluidd-core/fluidd | typescript-javascript | medium | medium | 39279 | 0.036 s | 33.4 MiB | 1081495 |
| a54552239/pearProject | typescript-javascript | medium | medium | 12308 | 0.015 s | 21.4 MiB | 826297 |
| umicro/uView2.0 | typescript-javascript | medium | medium | 20293 | 0.022 s | 24.9 MiB | 941720 |
| stavyan/TinyShop-UniApp | typescript-javascript | medium | medium | 22036 | 1.388 s | 112.7 MiB | 15874 |
| N3-components/N3-components | typescript-javascript | large | large | 179301 | 1.416 s | 277.1 MiB | 126627 |
| gongfuxiang/shopxo-uniapp | typescript-javascript | large | large | 180390 | 0.759 s | 303.2 MiB | 237613 |
| gooking/uni-app-mall | typescript-javascript | large | large | 154319 | 0.374 s | 201.1 MiB | 412763 |
| dcloudio/uni-admin | typescript-javascript | large | large | 67902 | 1.217 s | 215.4 MiB | 55809 |
| HolodexNet/Holodex | typescript-javascript | medium | medium | 21867 | 0.019 s | 30.5 MiB | 1140265 |
| FXLP/MarkTool | typescript-javascript | medium | medium | 17996 | 0.020 s | 25.3 MiB | 899487 |
| ITmonkey-cn/shopro-uniapp | typescript-javascript | medium | medium | 26214 | 0.021 s | 28.5 MiB | 1251369 |
| auto-i18n/auto-i18n-translation-plugins | typescript-javascript | medium | medium | 11593 | 0.015 s | 19.5 MiB | 795933 |
| MegEngine/MegSpot | typescript-javascript | medium | medium | 15026 | 0.079 s | 46.0 MiB | 189701 |
| Akryum/guijs | typescript-javascript | medium | medium | 22392 | 0.033 s | 29.9 MiB | 669361 |
| SNFocus/approvalFlow | typescript-javascript | medium | medium | 20168 | 0.028 s | 23.1 MiB | 722861 |
| ClickerMonkey/dayspan-vuetify | typescript-javascript | medium | medium | 10090 | 0.026 s | 27.0 MiB | 394956 |
| Tucsky/aggr | typescript-javascript | medium | medium | 33619 | 0.021 s | 33.0 MiB | 1564587 |
| galaxy-s10/billd-desk | typescript-javascript | small | small | 9987 | 0.011 s | 19.3 MiB | 892420 |
| zouzhibin/zb-admin | typescript-javascript | medium | medium | 12797 | 0.015 s | 21.4 MiB | 872823 |
| CorentinTh/it-tools | typescript-javascript | small | small | 9618 | 0.021 s | 19.3 MiB | 460108 |
| readpage/undraw-ui | typescript-javascript | small | small | 8180 | 0.015 s | 17.9 MiB | 559892 |
| jiangrui1994/CloudSaver | typescript-javascript | small | small | 4181 | 0.009 s | 16.4 MiB | 479968 |
| dromara/go-view | typescript-javascript | medium | medium | 22485 | 0.039 s | 24.6 MiB | 575557 |
| Hiram-Wong/zyfun | typescript-javascript | large | large | 144839 | 0.130 s | 200.2 MiB | 1116864 |
| quasarframework/quasar | typescript-javascript | large | large | 127459 | 0.193 s | 211.4 MiB | 660943 |
| snapshot-labs/snapshot-v1 | typescript-javascript | medium | medium | 28785 | 0.020 s | 27.2 MiB | 1407915 |
| HalseySpicy/Geeker-Admin | typescript-javascript | small | small | 8691 | 0.014 s | 19.1 MiB | 613426 |
| youzan/vant | typescript-javascript | medium | medium | 41040 | 0.044 s | 40.3 MiB | 930027 |
| thinkgem/jeesite | typescript-javascript | medium | medium | 49070 | 0.058 s | 55.4 MiB | 840713 |
| FreeTubeApp/FreeTube | typescript-javascript | medium | medium | 34861 | 0.022 s | 34.3 MiB | 1556335 |
| romainsimon/uisfx | typescript-javascript | small | small | 4665 | 0.013 s | 19.1 MiB | 353791 |
| vueuse/vueuse | typescript-javascript | medium | medium | 26071 | 0.041 s | 49.4 MiB | 641685 |
| HuLaSpark/HuLa | typescript-javascript | large | large | 51321 | 22.697 s | 276.0 MiB | 2261 |
| antfu-collective/icones | typescript-javascript | small | small | 6920 | 0.010 s | 17.7 MiB | 712041 |
| AutomaApp/automa | typescript-javascript | medium | medium | 38088 | 0.020 s | 32.1 MiB | 1863834 |
| BaudDance/SerialAssistant | typescript-javascript | medium | medium | 10174 | 0.015 s | 21.2 MiB | 671348 |
| MoeKoeMusic/MoeKoeMusic | typescript-javascript | medium | medium | 18113 | 0.013 s | 24.4 MiB | 1387797 |
| lin-xin/vue-manage-system | typescript-javascript | small | small | 2946 | 0.009 s | 14.1 MiB | 341456 |
| VueTorrent/VueTorrent | typescript-javascript | medium | medium | 16927 | 0.021 s | 25.0 MiB | 805040 |
| yangzongzhuan/RuoYi-Vue3 | typescript-javascript | medium | medium | 11407 | 0.013 s | 20.4 MiB | 883462 |
| lkw199711/smanga | typescript-javascript | medium | medium | 25185 | 0.022 s | 32.2 MiB | 1168298 |
| Datlyfe/jira_clone | typescript-javascript | small | small | 4442 | 0.011 s | 16.2 MiB | 401632 |
| jd-opensource/nutui | typescript-javascript | medium | medium | 49371 | 0.060 s | 51.0 MiB | 823222 |
| newbee-ltd/newbee-mall-vue3-app | typescript-javascript | small | small | 5520 | 0.010 s | 19.7 MiB | 540336 |
| elk-zone/elk | typescript-javascript | medium | medium | 14317 | 0.015 s | 21.4 MiB | 926412 |
| doocs/md | typescript-javascript | medium | medium | 49236 | 0.035 s | 53.1 MiB | 1422584 |
| x007xyz/flycut | typescript-javascript | small | small | 5857 | 0.012 s | 19.4 MiB | 503334 |
| jekip/naive-ui-admin | typescript-javascript | medium | medium | 11000 | 0.014 s | 18.2 MiB | 774525 |
| macrozheng/mall-admin-web | typescript-javascript | medium | medium | 11927 | 0.229 s | 115.8 MiB | 52089 |
| zyronon/TypeWords | typescript-javascript | medium | medium | 29319 | 0.338 s | 83.3 MiB | 86817 |
| EKKOLearnAI/ekko-studio | typescript-javascript | large | large | 313235 | 0.205 s | 305.9 MiB | 1524291 |
| october-coder/api-check | typescript-javascript | small | small | 4317 | 0.009 s | 15.3 MiB | 464333 |
| homer-dashboard/homer | typescript-javascript | small | small | 5020 | 0.010 s | 16.2 MiB | 511399 |
| hslr-s/sun-panel | typescript-javascript | small | small | 8354 | 0.024 s | 22.9 MiB | 345561 |
| kaangiray26/geddit-app | typescript-javascript | small | small | 3543 | 0.011 s | 17.3 MiB | 320112 |
| varletjs/varlet | typescript-javascript | medium | medium | 41250 | 0.050 s | 47.4 MiB | 827020 |
| kinopio-club/kinopio-client | typescript-javascript | large | large | 54932 | 0.035 s | 53.6 MiB | 1577095 |
| Hacker233/resume-design | typescript-javascript | large | large | 95396 | 0.086 s | 81.0 MiB | 1105940 |
| JosephusPaye/Keen-UI | typescript-javascript | large | large | 85062 | 0.616 s | 216.3 MiB | 138196 |
| yudaocode/yudao-ui-admin-vue3 | typescript-javascript | large | large | 244434 | 0.294 s | 158.9 MiB | 830536 |
| itq5/OpenClaw-Admin | typescript-javascript | large | large | 55828 | 0.032 s | 52.7 MiB | 1766485 |
| yenche123/liubai | typescript-javascript | large | large | 105213 | 0.060 s | 62.6 MiB | 1768081 |
| epicmaxco/vuestic-ui | typescript-javascript | large | large | 65906 | 0.106 s | 86.2 MiB | 620888 |
| arco-design/arco-design-vue | typescript-javascript | large | large | 123587 | 0.091 s | 101.5 MiB | 1364917 |
| Simon-He95/markstream-vue | typescript-javascript | large | large | 170014 | 0.149 s | 152.1 MiB | 1143394 |
| KunMoe/kun-galgame-forum | typescript-javascript | large | large | 58586 | 0.184 s | 187.1 MiB | 318704 |
| staniel359/muffon | typescript-javascript | large | large | 93925 | 0.159 s | 52.7 MiB | 590302 |

Largest repository: stablyai/orca with 3455327 Production lines, 3.274 s median wall time, and 2479.7 MiB peak RSS.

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
| [googleapis/google-api-php-client](https://github.com/googleapis/google-api-php-client) | `d063284a621f` | FAIL (exit code 0) |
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
| [fruitcake/laravel-debugbar](https://github.com/fruitcake/laravel-debugbar) | `033b34a64489` | FAIL (exit code 0) |
| [sebastianbergmann/php-code-coverage](https://github.com/sebastianbergmann/php-code-coverage) | `d1932d4a2759` | PASS (exit code 0) |
| [ellite/Wallos](https://github.com/ellite/Wallos) | `6e43a0d81997` | PASS (exit code 0) |
| [FTXInfotech/laravel-adminpanel](https://github.com/FTXInfotech/laravel-adminpanel) | `35b45f461dd3` | PASS (exit code 0) |
| [bcit-ci/CodeIgniter](https://github.com/bcit-ci/CodeIgniter) | `3658d731eaab` | PASS (exit code 0) |
| [nikic/PHP-Parser](https://github.com/nikic/PHP-Parser) | `24c72b4d8413` | FAIL (exit code 0) |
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
| [PHPOffice/PhpSpreadsheet](https://github.com/PHPOffice/PhpSpreadsheet) | `d7fb3e9505e2` | FAIL (exit code 0) |
| [phpmyadmin/phpmyadmin](https://github.com/phpmyadmin/phpmyadmin) | `8d3a2d5ddef2` | PASS (exit code 0) |
| [pdepend/pdepend](https://github.com/pdepend/pdepend) | `934ebec1f1ed` | PASS (exit code 0) |
| [vrana/adminer](https://github.com/vrana/adminer) | `ffb07d20f08a` | FAIL (exit code 0) |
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
| [dompdf/dompdf](https://github.com/dompdf/dompdf) | `0b4d9ef5c008` | FAIL (exit code 0) |
| [octobercms/october](https://github.com/octobercms/october) | `84ddc71413b5` | PASS (exit code 0) |
| [roundcube/roundcubemail](https://github.com/roundcube/roundcubemail) | `b8f1e741f983` | FAIL (exit code 0) |
| [libretime/libretime](https://github.com/libretime/libretime) | `97290cf3a340` | FAIL (exit code 0) |
| [z-song/laravel-admin](https://github.com/z-song/laravel-admin) | `67c441eb78ec` | FAIL (exit code 0) |
| [laramint/laravel-brain](https://github.com/laramint/laravel-brain) | `07df09a40269` | FAIL (exit code 0) |
| [nextcloud/all-in-one](https://github.com/nextcloud/all-in-one) | `5446eb3eb4f0` | PASS (exit code 0) |
| [open-telemetry/opentelemetry-php](https://github.com/open-telemetry/opentelemetry-php) | `241b4724a91d` | PASS (exit code 0) |
| [anonaddy/anonaddy](https://github.com/anonaddy/anonaddy) | `6a6fcc063ee6` | PASS (exit code 0) |
| [vanilophp/framework](https://github.com/vanilophp/framework) | `770ed17366eb` | PASS (exit code 0) |
| [Codeception/Codeception](https://github.com/Codeception/Codeception) | `87a32e4f3a97` | FAIL (exit code 0) |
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
| [flame-engine/flame](https://github.com/flame-engine/flame) | `28425cc29dc3` | FAIL (exit code 0) |
| [miru-project/miru-app](https://github.com/miru-project/miru-app) | `8599d0dbfbb1` | PASS (exit code 0) |
| [KaringX/clashmi](https://github.com/KaringX/clashmi) | `d5dbd5090949` | PASS (exit code 0) |
| [Sky24n/flutter_wanandroid](https://github.com/Sky24n/flutter_wanandroid) | `51061b34a492` | PASS (exit code 0) |
| [StacDev/stac](https://github.com/StacDev/stac) | `45073378a971` | FAIL (exit code 0) |
| [ComicSparks/jasmine](https://github.com/ComicSparks/jasmine) | `3e2d53fd6bb9` | PASS (exit code 0) |
| [mirarr-app/network-checker](https://github.com/mirarr-app/network-checker) | `d450fdc5e355` | FAIL (exit code 0) |
| [btwld/fvm](https://github.com/btwld/fvm) | `6d8104b334aa` | PASS (exit code 0) |
| [RivaanRanawat/instagram-flutter-clone](https://github.com/RivaanRanawat/instagram-flutter-clone) | `b43f9c7871d4` | PASS (exit code 0) |
| [liuchuancong/pure_live_TV](https://github.com/liuchuancong/pure_live_TV) | `6a1186630b41` | PASS (exit code 0) |
| [4seer/openflutterecommerceapp](https://github.com/4seer/openflutterecommerceapp) | `92496f69f280` | PASS (exit code 0) |
| [jesusrp98/spacex-go](https://github.com/jesusrp98/spacex-go) | `e797faead941` | FAIL (exit code 0) |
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
| [guilherme-v/flutter-clean-architecture-example](https://github.com/guilherme-v/flutter-clean-architecture-example) | `9d506dcf58c7` | FAIL (exit code 0) |
| [GitJournal/GitJournal](https://github.com/GitJournal/GitJournal) | `c8a67e098db0` | PASS (exit code 0) |
| [YuanDevTeam/OneXray](https://github.com/YuanDevTeam/OneXray) | `9ecde06d61f5` | PASS (exit code 0) |
| [sass/dart-sass](https://github.com/sass/dart-sass) | `1bb305d1b424` | FAIL (exit code 0) |
| [avdept/JellyBoxPlayer](https://github.com/avdept/JellyBoxPlayer) | `8cf5e8601504` | PASS (exit code 0) |
| [TheAlphamerc/flutter_twitter_clone](https://github.com/TheAlphamerc/flutter_twitter_clone) | `9e8defdebefa` | PASS (exit code 0) |
| [ryanheise/audio_service](https://github.com/ryanheise/audio_service) | `da405ddd0784` | PASS (exit code 0) |
| [bostrot/wslmanager](https://github.com/bostrot/wslmanager) | `77e5e6d83e2b` | PASS (exit code 0) |
| [xuelongqy/flutter_easy_refresh](https://github.com/xuelongqy/flutter_easy_refresh) | `dcdbb8143e12` | PASS (exit code 0) |
| [Sky24n/GreenTravel](https://github.com/Sky24n/GreenTravel) | `1fa8ef511dd9` | PASS (exit code 0) |
| [isar/isar](https://github.com/isar/isar) | `713001bf1615` | FAIL (exit code 0) |
| [dart-lang/build](https://github.com/dart-lang/build) | `0596d4da48f0` | PASS (exit code 0) |
| [akaMrNagar/Mindful](https://github.com/akaMrNagar/Mindful) | `b6eb68d50046` | PASS (exit code 0) |
| [gskinnerTeam/flutter-folio](https://github.com/gskinnerTeam/flutter-folio) | `be0cfa2fa54a` | PASS (exit code 0) |
| [tekartik/sembast.dart](https://github.com/tekartik/sembast.dart) | `013e3a7a0f2d` | PASS (exit code 0) |
| [pichillilorenzo/flutter_inappwebview](https://github.com/pichillilorenzo/flutter_inappwebview) | `17527cae5a33` | PASS (exit code 0) |
| [cddqssc/Caption-Trans](https://github.com/cddqssc/Caption-Trans) | `250391a81d73` | PASS (exit code 0) |
| [HTWMedia/HTV](https://github.com/HTWMedia/HTV) | `ba60d211274c` | PASS (exit code 0) |
| [roughike/inKino](https://github.com/roughike/inKino) | `d406a23c3b57` | PASS (exit code 0) |
| [Tarikul711/flutter-ecommerce](https://github.com/Tarikul711/flutter-ecommerce) | `99088b3fcc0c` | FAIL (exit code 0) |
| [best-flutter/flutter_swiper](https://github.com/best-flutter/flutter_swiper) | `71eb23671d46` | PASS (exit code 0) |
| [Tkko/Flutter_Pinput](https://github.com/Tkko/Flutter_Pinput) | `c1b4f881b167` | PASS (exit code 0) |
| [GhostenEditor/Ghosten-Player](https://github.com/GhostenEditor/Ghosten-Player) | `8c4fc325c2f8` | PASS (exit code 0) |
| [ReactiveX/rxdart](https://github.com/ReactiveX/rxdart) | `d1f3ba64f716` | PASS (exit code 0) |
| [kangpeiqin/bilivideo_down](https://github.com/kangpeiqin/bilivideo_down) | `15848a641229` | FAIL (exit code 0) |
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
| [goplus/xgo](https://github.com/goplus/xgo) | `c70869bd8cc9` | FAIL (exit code 0) |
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
| [dinedal/textql](https://github.com/dinedal/textql) | `e6545d501ca9` | FAIL (exit code 0) |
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
| Orphan files | 100 | 100 | 85 | 85.00% |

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

Seed `450845187fcf2345`; 100 of 142125 Findings.

- `simolus3/drift future/drift3/test/test_utils/mocks.dart:56 else-after-return`
- `v2ray/v2ray-core infra/conf/dns.go:125 else-after-return`
- `matthiaskrgr/cargo-cache src/commands/query.rs:178 redundant-closure`
- `oumi-ai/oumi src/oumi/builders/data.py:163 else-after-return`
- `yuaotian/go-cursor-help scripts/run/cursor_linux_id_modifier.sh:423 else-after-return`
- `pgq/pgq mk/catsql.py:57 else-after-return`
- `googleapis/google-api-php-client src/Utils/UriTemplate.php:173 else-after-return`
- `affaan-m/ECC skills/continuous-learning-v2/agents/session-guardian.sh:91 else-after-return`
- `alibaba/flutter-go lib/model/widget.dart:234 else-after-return`
- `goplus/xgo cl/_testxgo/deco1/out.go:18 trailing-bare-return`
- `yuxino/Mimi shared/mimi-android-jni/src/runtime/contracts.rs:67 redundant-closure`
- `superdesigndev/treg src/treg/archive.py:1724 trailing-bare-return`
- `233boy/v2ray src/core.sh:875 redundant-exit-status-check`
- `lerocha/chinook-database docker/init-db2.sh:27 else-after-return`
- `mlazarov/supervisord-monitor system/database/DB_driver.php:1024 else-after-return`
- `elie222/rakazo packages/adapters/src/runtime/context/context-selection.ts:860 trailing-bare-return`
- `lollipopkit/flutter_server_box crates/sbm_ffi/src/frb_generated.rs:10107 else-after-return`
- `NyaaPantsu/nyaa apidoc/main.js:501 trailing-bare-return`
- `jeremychone/rust-genai src/adapter/adapters/anthropic/ant_model.rs:132 else-after-return`
- `dflook/terraform-github-actions image/src/terraform/module.py:61 else-after-return`
- `ublue-os/bazzite system_files/desktop/shared/usr/share/ublue-os/bazaar/hooks.py:182 else-after-return`
- `ether-camp/ethereum-harmony src/main/resources/static/js/vendor/jquery.terminal-0.8.8_custom.js:3816 else-after-return`
- `sebastianbergmann/php-code-coverage tests/_files/source_without_namespace.php:15 ternary-yields-boolean`
- `anomalyco/opencode packages/cli-rs/crates/local/src/channel.rs:22 redundant-closure`
- `GimelStudio/GimelStudio lib/services/node_registry_service.dart:20 else-after-return`
- `ThreeDotsLabs/watermill components/cqrs/event_processor_group.go:265 else-after-return`
- `crossbeam-rs/crossbeam crossbeam-channel/tests/select.rs:1520 else-after-return`
- `FoundationAgents/MetaGPT tests/metagpt/provider/test_spark_api.py:42 else-after-return`
- `spaceship-prompt/spaceship-prompt sections/haxe.zsh:31 redundant-exit-status-check`
- `siqichen-usc/LeetCode-SQL-Summary Subquery/Simple-Subquery/614_Second_Degree_Follower.sql:4 having-without-aggregate`
- `osgochina/swoole-crontab src/public/static/jquery-ui/js/jquery-ui-1.10.4.custom.js:13613 else-after-return`
- `evolus/pencil app/pencil-core/document/document.js:159 conditional-yields-boolean`
- `ReactiveX/rxdart packages/rxdart/lib/src/subjects/replay_subject.dart:92 else-after-return`
- `mudler/LocalRecall static/js/collectionManager.js:56 else-after-return`
- `rtk-ai/rtk src/lib.rs:3111 else-after-return`
- `concept-graphs/concept-graphs conceptgraph/utils/general_utils.py:38 else-after-return`
- `scop/bash-completion test/t/conftest.py:911 else-after-return`
- `darold/pgFormatter t/pg-test-files/sql/collate.icu.utf8.sql:882 having-without-aggregate`
- `laravel/framework src/Illuminate/Foundation/Support/Providers/EventServiceProvider.php:113 else-after-return`
- `codebymitch/TitanBot src/commands/Community/app-admin.js:544 else-after-return`
- `Notsfsssf/pixez-flutter plugins/rhttp/rhttp/rust/src/frb_generated.rs:920 trailing-return`
- `gin-gonic/gin context.go:1066 if-else-returns-boolean`
- `bbqsrc/cargo-ndk src/cargo.rs:95 redundant-closure`
- `abi/screenshot-to-code backend/routes/generate_code.py:546 trailing-bare-return`
- `bioconda/bioconda-recipes recipes/tobias/setup.py:48 else-after-return`
- `pljson/pljson build-release-win.sh:9 useless-cat`
- `phpstan/phpstan docker/prune-turbo-ext.sh:22 else-after-return`
- `appandflow/react-native-ease .yarn/releases/yarn-4.11.0.cjs:266 else-after-return`
- `dart-lang/build built_types/built_collection/lib/src/list/built_list.dart:29 else-after-return`
- `kubernetes-sigs/external-dns registry/mapper/mapper.go:123 if-else-returns-boolean`
- `jpochyla/psst psst-gui/src/webapi/local.rs:395 else-after-return`
- `browser-use/browser-use bin/lint.sh:96 else-after-return`
- `mbadolato/iTerm2-Color-Schemes tools/gen.py:196 else-after-return`
- `aquametalabs/aquameta scripts/install-bundles.sh:112 legacy-backticks`
- `HaschekSolutions/pictshare src/storage-controllers/ftp.controller.php:58 ternary-yields-boolean`
- `webdriverio/webdriverio packages/webdriverio/src/commands/browser/setCookies.ts:135 trailing-bare-return`
- `pichillilorenzo/flutter_inappwebview flutter_inappwebview_platform_interface/lib/src/util.dart:133 else-after-return`
- `gohugoio/hugo tpl/tplimpl/templatetransform.go:220 if-else-returns-boolean`
- `vercel-labs/agent-browser cli/src/native/flow/hosts.rs:78 redundant-closure`
- `baidu/DDParser ddparser/ernie/modeling_ernie.py:61 else-after-return`
- `akinomyoga/ble.sh archive/getopt1.sh:160 else-after-return`
- `utPLSQL/utPLSQL .github/scripts/validate_report_files.sh:66 else-after-return`
- `Intervention/image src/Colors/Rgb/Decoders/NamedColorDecoder.php:24 ternary-yields-boolean`
- `earendil-works/pi packages/ai/src/api/openai-completions.ts:1197 else-after-return`
- `TheAlphamerc/flutter_twitter_clone lib/ui/page/message/chatListPage.dart:59 else-after-return`
- `faceair/clash-speedtest result_filter.go:50 if-else-returns-boolean`
- `openai/codex codex-rs/core/src/compact_remote_v2.rs:835 else-after-return`
- `runesleo/x-reader x_reader/fetchers/youtube.py:360 else-after-return`
- `conversun/fnos-apps test/test-wizard.sh:22 else-after-return`
- `sivers/sivers public/sive.rs/ti.sh:313 else-after-return`
- `koel/koel app/Repositories/SongRepository.php:378 else-after-return`
- `LING71671/Open-ClaudeCode plugins/plugin-dev/skills/agent-development/scripts/validate-agent.sh:214 else-after-return`
- `firebase/flutterfire packages/firebase_auth/firebase_auth/lib/src/firebase_auth.dart:605 catch-only-rethrows`
- `lib/pq conn.go:778 else-after-return`
- `typst/typst crates/typst-library/src/layout/corners.rs:213 else-after-return`
- `langchain-ai/langchain libs/langchain/scripts/lint_imports.sh:37 else-after-return`
- `frankbria/ralph-claude-code ralph_loop.sh:2501 else-after-return`
- `erikdarlingdata/DarlingData sp_PerfCheck/sp_PerfCheck.sql:2029 having-without-aggregate`
- `nextcloud/all-in-one php/src/Data/ConfigurationManager.php:617 if-else-returns-boolean`
- `deepseek-ai/deepseek-harness scripts/wine-windows-gates.sh:107 else-after-return`
- `CarGuo/gsy_github_app_flutter lib/widget/state/gsy_list_state.dart:115 trailing-bare-return`
- `JuliusBrussee/caveman src/hooks/uninstall.sh:75 else-after-return`
- `pkgxdev/pkgx crates/lib/src/utils.rs:15 else-after-return`
- `kennbroorg/iKy backend/modules/sherlock/sherlock_tasks.py:154 trailing-bare-return`
- `OthmanAdi/planning-with-files .cursor/skills/planning-with-files/scripts/init-session.sh:237 else-after-return`
- `crtsh/certwatch_db jobs/restart_app_monitor.sh:4 legacy-backticks`
- `Seldaek/monolog src/Monolog/Handler/SocketHandler.php:432 else-after-return`
- `adamwdraper/Numeral-js src/numeral.js:557 else-after-return`
- `miru-project/miru-app lib/models/manga_setting.g.dart:230 else-after-return`
- `goksan/statusnook packer/scripts/99-img-check.sh:232 else-after-return`
- `FuelLabs/sway test/src/snapshot/mod.rs:255 else-after-return`
- `MemPalace/mempalace benchmarks/test_ollama_ornith_routine.py:432 else-after-return`
- `tw93/Mole lib/manage/update.sh:106 else-after-return`
- `starkfell/100DaysOfIaC resources/day57/createpostgres.sh:249 redundant-exit-status-check`
- `fruitcake/laravel-debugbar docs/overrides/shortcodes.py:48 else-after-return`
- `stablyai/orca resources/plugins/declarative/orca-test-hooks.mjs:118 else-after-return`
- `bp74/StageXL lib/src/text/text_field.dart:279 else-after-return`
- `zombiezen/go-sqlite sqlitefile/file.go:97 if-else-returns-boolean`
- `omerbenamram/evtx src/mta.rs:415 redundant-closure`
- `usestrix/strix strix/interface/viewer/static/assets/index-N7_-0tFr.js:498 else-after-return`

### Orphan files

Seed `450845187fcf2345`; 100 of 99657 Findings.

- `Sky24n/GreenTravel green_travel_a/lib/res/colors.dart unreferenced`
- `clash-verge-rev/clash-verge-rev scripts-workflow/release.mjs unreferenced`
- `rustdesk/rustdesk src/server/wayland.rs unreferenced`
- `octobercms/october modules/cms/classes/LayoutCode.php unreferenced`
- `Chachamaru127/claude-code-harness go/internal/dialogloop/livemsg_peer.go test-only`
- `Graphify-Labs/graphify worked/httpx/raw/exceptions.py unreferenced`
- `gofiber/fiber internal/loggertest/loggertest.go test-only`
- `stac-utils/pgstac src/pgstac-migrate/src/pgstac_migrate/compat.py unreferenced`
- `Chevey339/kelivo lib/desktop/setting/user_profile_pane.dart unreferenced`
- `keystonejs/keystone packages/core/src/admin-ui/components/GraphQLErrorNotice.tsx test-only`
- `yuxino/Mimi src-tauri/src/development/probes/live_translate_input_probe/soak.rs unreferenced`
- `anonaddy/anonaddy app/Mail/MailboxHeader.php test-only`
- `google/oss-fuzz infra/cifuzz/filestore/github_actions/github_api.py unreferenced`
- `Alishahryar1/free-claude-code smoke/desktop/rebuild_sdist.py unreferenced`
- `google/pprof internal/proftest/proftest.go test-only`
- `NixOS/hydra subprojects/hydra-queue-runner/src/io/stats/other.rs unreferenced`
- `dart-lang/build built_types/built_collection/lib/src/internal/test_helpers.dart test-only`
- `runtipi/runtipi packages/backend/src/modules/user-config/dto/get-user-config.dto.ts unreferenced`
- `alloy-rs/core crates/sol-macro/doctests/types.rs unreferenced`
- `opencart/opencart upload/assets/codemirror/mode/verilog/verilog.js unreferenced`
- `PeonPing/peon-ping video/src/KirovPreview.tsx unreferenced`
- `oumi-ai/oumi src/oumi/verl_grpo/pipeline.py test-only`
- `failsafe-security/artex internal/englishguard/guard.go unreferenced`
- `journeyapps/node-sqlcipher cloudformation/ci.template.js unreferenced`
- `dart-lang/pub-dev pkg/pub_integration/lib/src/scenarios/like_package.dart unreferenced`
- `anomalyco/opencode packages/session-ui/src/components/markdown.worker.ts unreferenced`
- `actix/actix-web actix-web/src/http/header/any_or_some.rs unreferenced`
- `investbrainapp/investbrain resources/views/components/ui/confirmation-modal.blade.php unreferenced`
- `Cloud-Wala-Banda/Labs-Solutions Importing Data to a Firestore Database/importTestData.js unreferenced`
- `odysseus-dev/odysseus src/tools/__init__.py test-only`
- `usememos/memos internal/testutil/image.go test-only`
- `basedosdados/sdk bases/br_cgu_servidores_executivo_federal/code_/settings.py unreferenced`
- `cddqssc/Caption-Trans lib/services/audio/audio_extractor.dart unreferenced`
- `n8n-io/n8n packages/@n8n/db/src/migrations/sqlite/1674138566000-AddStatusToExecutions.ts unreferenced`
- `kata-containers/kata-containers src/tools/csi-kata-directvolume/internal/endpoint.go unreferenced`
- `solidtime-io/solidtime resources/js/packages/ui/src/select/SelectContent.vue unreferenced`
- `Dicklesworthstone/agentic_coding_flywheel_setup apps/web/components/learn/section-header.tsx unreferenced`
- `gcovr/gcovr src/gcovr/formats/gcov/parser/text.py unreferenced`
- `multica-ai/multica packages/views/navigation/types.ts unreferenced`
- `OHDSI/Vocabulary-v5.0 working/community_contribution_pipeline/azure_proxy_api/test-local.js unreferenced`
- `Davies-K/Taskez lib/widgets/DarkBackground/darkSplitBackground.dart unreferenced`
- `DevExpress/testcafe src/native-automation/client/input.ts unreferenced`
- `bottlerocket-os/bottlerocket packages/packages.rs unreferenced`
- `aimeos/aimeos-laravel views/catalog/detail.blade.php unreferenced`
- `replicatedhq/kURL bin/generate-addons.js unreferenced`
- `microsoft/markitdown packages/markitdown/src/markitdown/converter_utils/__init__.py test-only`
- `ThreeDotsLabs/watermill internal/publisher/retry.go test-only`
- `supabase-community/supabase-graphql-example app/postcss.config.js unreferenced`
- `avdept/JellyBoxPlayer lib/src/presentation/widgets/desktop_dialog.dart unreferenced`
- `DietrichGebert/ponytail hooks/band/board.ts test-only`
- `image-rs/imageproc src/proptest_utils.rs unreferenced`
- `coollabsio/coolify resources/views/livewire/project/service/database-backups.blade.php unreferenced`
- `awslabs/mcp src/aws-iot-sitewise-mcp-server/awslabs/aws_iot_sitewise_mcp_server/tools/__init__.py unreferenced`
- `gogs/gogs internal/dbtest/dbtest.go test-only`
- `pgflow-dev/pgflow apps/demo/supabase/flows/index.ts unreferenced`
- `ubuntu/app-center packages/app_center/lib/apps/apps.dart test-only`
- `usekaneo/kaneo apps/web/src/types/task/index.ts unreferenced`
- `databendlabs/databend src/query/script_udf_support/src/transform_udf_script_stub.rs unreferenced`
- `phpstan/phpstan website/src/js/blog.ts unreferenced`
- `abi/screenshot-to-code backend/codegen/utils.py test-only`
- `etcd-io/bbolt internal/btesting/btesting.go test-only`
- `NikolayS/PgQue benchmark/gifs/r4_gif_v17_solarized.py unreferenced`
- `YuanDevTeam/OneXray build_scripts/app/windows_msix.py test-only`
- `LING71671/Open-ClaudeCode src/hooks/notifs/useNpmDeprecationNotification.tsx unreferenced`
- `napi-rs/napi-rs cli/codegen/index.ts test-only`
- `krayin/laravel-crm packages/Webkul/Contact/src/Database/Migrations/2021_09_22_194103_add_unique_index_to_name_in_organizations_table.php unreferenced`
- `binary-husky/gpt_academic crazy_functions/pdf_fns/breakdown_pdf_txt.py unreferenced`
- `goplus/xgo cmd/internal/mod/init.go unreferenced`
- `MontageD/nuxt-maopingshou store/article.js unreferenced`
- `sass/dart-sass lib/src/js/legacy/value/string.dart unreferenced`
- `bpmn-io/bpmn-js lib/features/snapping/index.js test-only`
- `unicity-aos/aos-ce capsules/capsule-users/src/platform_scenarios.rs unreferenced`
- `FTXInfotech/laravel-adminpanel app/Exceptions/Handler.php unreferenced`
- `xonsh/xonsh xompletions/sudo.py test-only`
- `alibaba/open-code-review pages/vitest.setup.ts unreferenced`
- `GitJournal/GitJournal lib/core/processors/text_visitor.dart test-only`
- `vercel/next.js packages/next-codemod/transforms/__testfixtures__/next-image-to-legacy-image/general.input.tsx unreferenced`
- `FuelLabs/fuels-rs packages/fuels-macros/src/setup_program_test/parsing.rs test-only`
- `grokability/snipe-it resources/lang/ca-ES/admin/consumables/table.php unreferenced`
- `wshobson/agents evals/verified/fixtures/public/db-profile-cache-collision/repo/app/cache.py unreferenced`
- `HoudiniGraphql/houdini packages/create-houdini/templates/react/src/+index.jsx unreferenced`
- `Tencent/mxflutter lib/src/widgets/src/packages/flutter/src/material/pickers/date_picker_header.dart unreferenced`
- `purifycss/purifycss src/CssTreeWalker.js unreferenced`
- `astral-sh/uv crates/uv-keyring/src/mock.rs unreferenced`
- `crater-invoice-inc/crater app/Console/Kernel.php unreferenced`
- `HypothesisWorks/hypothesis hypothesis/src/hypothesis/extra/dpcontracts.py test-only`
- `MHSanaei/3x-ui internal/testpg/isolate.go test-only`
- `gskinnerTeam/flutter-wonderous-app lib/_tools/artifact_download_helper.dart unreferenced`
- `morluto/rea src/hopper/HopperCleanup.ts test-only`
- `starship/starship src/test/mod.rs unreferenced`
- `firefly-iii/firefly-iii app/Transformers/WebhookTransformer.php unreferenced`
- `Panniantong/Agent-Reach agent_reach/runtime/update_notice.py test-only`
- `safebucket/safebucket internal/tests/integration/bootstrap/rustfs.go test-only`
- `Canardoux/flutter_sound td/taudio_web.dart unreferenced`
- `deepseek-ai/deepseek-harness python/sdk/src/deepseek_harness/office.py test-only`
- `typst/typst crates/typst-utils/src/duration.rs unreferenced`
- `Sylius/Sylius src/Sylius/Bundle/PromotionBundle/Form/DataTransformer/MoneyIntToLocalizedStringTransformer.php unreferenced`
- `kennbroorg/iKy backend/modules/tiktok/__init__.py unreferenced`
- `twpayne/go-geom internal/geomtest/geomtest.go test-only`
- `memex-lab/memex lib/agent/context/user_knowledge_context_service.dart test-only`

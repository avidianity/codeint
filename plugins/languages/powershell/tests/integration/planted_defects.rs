use std::collections::BTreeSet;

use codeint_lang_powershell::{
    POWERSHELL_FLAGGED_RULE_CATALOG, POWERSHELL_FLAGGED_RULES, POWERSHELL_HAZARD_RULE_CATALOG,
    POWERSHELL_HAZARD_RULES, PowerShell,
};
use codeint_model::{LanguagePlugin, RepoPath};

fn lower(path: &str, src: &str) -> codeint_model::FileModel {
    PowerShell
        .lower(&RepoPath::new(path).unwrap(), src, None)
        .unwrap_or_else(|err| panic!("failed to lower {path}: {err}"))
}

#[derive(Clone, Copy)]
enum RuleBucket {
    Flagged,
    Hazard,
}

fn matching_lines(bucket: RuleBucket, path: &str, src: &str, rule: &str) -> Vec<u32> {
    let model = lower(path, src);
    let (declared, entries): (&[&str], Vec<(u32, String)>) = match bucket {
        RuleBucket::Flagged => (
            POWERSHELL_FLAGGED_RULES,
            model
                .flagged_lines
                .into_iter()
                .map(|item| (item.line, item.rule))
                .collect(),
        ),
        RuleBucket::Hazard => (
            POWERSHELL_HAZARD_RULES,
            model
                .hazard_lines
                .into_iter()
                .map(|item| (item.line, item.rule))
                .collect(),
        ),
    };
    let known: BTreeSet<&str> = declared.iter().copied().collect();
    let mut lines = Vec::new();
    for (line, found_rule) in entries {
        assert!(
            known.contains(found_rule.as_str()),
            "undeclared {found_rule}"
        );
        if found_rule == rule {
            lines.push(line);
        }
    }
    lines
}

fn check_rule(
    bucket: RuleBucket,
    rule: &str,
    positive: &[(&str, &str, &[u32])],
    negative: &[(&str, &str)],
) {
    let label = match bucket {
        RuleBucket::Flagged => "flagged",
        RuleBucket::Hazard => "hazard",
    };
    for &(path, src, expected) in positive {
        let actual = matching_lines(bucket, path, src, rule);
        assert_eq!(
            actual, expected,
            "{label} {rule} mismatch on {path}:\n{src}"
        );
    }
    for &(path, src) in negative {
        let actual = matching_lines(bucket, path, src, rule);
        assert!(
            actual.is_empty(),
            "{label} {rule} unexpected hit {actual:?} on {path}:\n{src}"
        );
    }
}

fn assert_flagged_rule(rule: &str, hits: &[(&str, &str, &[u32])], misses: &[(&str, &str)]) {
    check_rule(RuleBucket::Flagged, rule, hits, misses);
}

fn assert_hazard_rule(rule: &str, hits: &[(&str, &str, &[u32])], misses: &[(&str, &str)]) {
    check_rule(RuleBucket::Hazard, rule, hits, misses);
}

#[test]
fn rule_catalogs_are_unique_non_empty_and_registered() {
    let flagged_keys: BTreeSet<&str> = POWERSHELL_FLAGGED_RULE_CATALOG
        .iter()
        .map(|r| r.key)
        .collect();
    assert_eq!(flagged_keys.len(), POWERSHELL_FLAGGED_RULES.len());
    assert_eq!(PowerShell.flagged_line_rules(), POWERSHELL_FLAGGED_RULES);

    let hazard_keys: BTreeSet<&str> = POWERSHELL_HAZARD_RULE_CATALOG
        .iter()
        .map(|r| r.key)
        .collect();
    assert_eq!(hazard_keys.len(), POWERSHELL_HAZARD_RULES.len());
    assert!(PowerShell.has_hazard_rules());
    assert_eq!(PowerShell.hazard_rules(), POWERSHELL_HAZARD_RULES);
}

#[test]
fn planted_defects_flagged_line_rules() {
    assert_flagged_rule(
        "else-after-return",
        &[
            (
                "a.ps1",
                "function Test-A($x) {\n    if ($x -gt 0) {\n        return 1\n    } else {\n        Write-Output 'neg'\n    }\n}\n",
                &[4, 5, 6],
            ),
            (
                "b.ps1",
                "function Test-B($x) {\n    if ($x -lt 0) {\n        throw 'bad'\n    } else {\n        Write-Output 'ok'\n    }\n}\n",
                &[4, 5, 6],
            ),
            (
                "c.ps1",
                "if ($missing) {\n    exit 1\n} else {\n    Write-Output 'go'\n}\n",
                &[3, 4, 5],
            ),
            (
                "d.ps1",
                "function Test-Chain($x) {\n    if ($x -eq 1) {\n        return 'one'\n    } elseif ($x -eq 2) {\n        return 'two'\n    } else {\n        Write-Output 'other'\n    }\n}\n",
                &[6, 7, 8],
            ),
        ],
        &[
            (
                "m1.ps1",
                "function Test-Ok($x) {\n    if ($x -gt 0) {\n        Write-Output 'pos'\n    } else {\n        Write-Output 'neg'\n    }\n}\n",
            ),
            (
                "m2.ps1",
                "function Test-Conditional($x) {\n    if ($x -gt 0) {\n        if ($x -gt 10) { return 1 }\n    } else {\n        Write-Output 'neg'\n    }\n}\n",
            ),
            (
                "m3.ps1",
                "function Test-PartialChain($x) {\n    if ($x -eq 1) {\n        Write-Output 'one'\n    } elseif ($x -eq 2) {\n        return 'two'\n    } else {\n        Write-Output 'other'\n    }\n}\n",
            ),
            (
                "m4.ps1",
                "$val = if ($missing) {\n    throw 'missing'\n} else {\n    'default'\n}\n",
            ),
            (
                "m5.ps1",
                "function Test-Bool($x) {\n    if ($x -gt 0) {\n        return $true\n    } else {\n        return $false\n    }\n}\n",
            ),
        ],
    );

    assert_flagged_rule(
        "if-else-returns-boolean",
        &[
            (
                "a.ps1",
                "function Test-Flag($x) {\n    if ($x -gt 0) {\n        return $true\n    } else {\n        return $false\n    }\n}\n",
                &[2, 3, 4, 5, 6],
            ),
            (
                "b.ps1",
                "function Test-Neg($x) {\n    if ($x -gt 0) {\n        return $FALSE;\n    } else {\n        return $TRUE;\n    }\n}\n",
                &[2, 3, 4, 5, 6],
            ),
            (
                "c.ps1",
                "function Test-Follow($x) {\n    if ($x -gt 0) {\n        return $true\n    }\n    return $false\n}\n",
                &[2, 3, 4, 5],
            ),
        ],
        &[
            (
                "m1.ps1",
                "function Test-Same($x) {\n    if ($x -gt 0) {\n        return $true\n    } else {\n        return $true\n    }\n}\n",
            ),
            (
                "m2.ps1",
                "function Test-ElseIf($x) {\n    if ($x -gt 0) {\n        return $true\n    } elseif ($x -lt 0) {\n        return $false\n    } else {\n        return $true\n    }\n}\n",
            ),
            (
                "m3.ps1",
                "function Test-SideEffect($x) {\n    if ($x -gt 0) {\n        Write-Verbose 'yes'\n        return $true\n    } else {\n        return $false\n    }\n}\n",
            ),
        ],
    );

    assert_flagged_rule(
        "ternary-yields-boolean",
        &[
            ("a.ps1", "$ok = $count -gt 0 ? $true : $false\n", &[1]),
            ("b.ps1", "$no = $flag ? $FALSE : $TRUE\n", &[1]),
        ],
        &[
            ("m1.ps1", "$label = $flag ? 'yes' : 'no'\n"),
            ("m2.ps1", "$same = $flag ? $true : $true\n"),
            ("m3.ps1", "$items | ? { $_.Active }\n"),
            ("m4.ps1", "Write-Output '$flag ? $true : $false'\n"),
        ],
    );

    assert_flagged_rule(
        "redundant-boolean-comparison",
        &[
            (
                "a.ps1",
                "if ($enabled -eq $true) { Write-Output 'on' }\n",
                &[1],
            ),
            (
                "b.ps1",
                "if ($enabled -ne $false) { Write-Output 'on' }\n",
                &[1],
            ),
            (
                "c.ps1",
                "if ($false -eq $flag) { Write-Output 'off' }\n",
                &[1],
            ),
            ("d.ps1", "if ($? -eq $true) { Write-Output 'ok' }\n", &[1]),
            (
                "e.ps1",
                "if ($cfg.Enabled -ieq $TRUE) { Write-Output 'on' }\n",
                &[1],
            ),
            (
                "f.ps1",
                "if (($a -gt 1) -eq $false) { Write-Output 'no' }\n",
                &[1],
            ),
        ],
        &[
            ("m1.ps1", "if ($enabled) { Write-Output 'on' }\n"),
            ("m2.ps1", "if (-not $enabled) { Write-Output 'off' }\n"),
            ("m3.ps1", "if ($LASTEXITCODE -eq 0) { Write-Output 'ok' }\n"),
            ("m4.ps1", "if ($null -eq $flag) { Write-Output 'unset' }\n"),
            (
                "m5.ps1",
                "# if ($enabled -eq $true) {}\nWrite-Output '$enabled -eq $true'\n",
            ),
            ("m6.ps1", "Write-Host -eq $true\n"),
        ],
    );

    assert_flagged_rule(
        "useless-get-content",
        &[
            (
                "a.ps1",
                "Get-Content app.log | Select-String 'ERROR'\n",
                &[1],
            ),
            ("b.ps1", "gc -Path $logFile | sls -Pattern 'WARN'\n", &[1]),
            ("c.ps1", "cat ./notes.txt | Select-String 'todo'\n", &[1]),
        ],
        &[
            ("m1.ps1", "Select-String -Path app.log -Pattern 'ERROR'\n"),
            (
                "m2.ps1",
                "Get-Content a.log, b.log | Select-String 'ERROR'\n",
            ),
            ("m3.ps1", "Get-Content *.log | Select-String 'ERROR'\n"),
            (
                "m4.ps1",
                "Get-Content -Raw app.log | Select-String 'ERROR'\n",
            ),
            (
                "m5.ps1",
                "Get-Content -Encoding UTF8 app.log | Select-String 'ERROR'\n",
            ),
            (
                "m6.ps1",
                "Get-Content app.log | Where-Object { $_ -match 'ERROR' }\n",
            ),
            ("m7.ps1", "$paths | Get-Content | Select-String 'ERROR'\n"),
        ],
    );

    assert_flagged_rule(
        "catch-only-rethrows",
        &[
            (
                "a.ps1",
                "try {\n    Invoke-Work\n} catch {\n    throw\n}\n",
                &[3, 4, 5],
            ),
            (
                "b.ps1",
                "try {\n    Invoke-Work\n} catch [System.IO.IOException] {\n    throw $_\n}\n",
                &[3, 4, 5],
            ),
            (
                "c.ps1",
                "try {\n    Invoke-Work\n} catch {\n    throw $PSItem;\n}\n",
                &[3, 4, 5],
            ),
        ],
        &[
            (
                "m1.ps1",
                "try {\n    Invoke-Work\n} catch {\n    Write-Warning $_.Exception.Message\n    throw\n}\n",
            ),
            (
                "m2.ps1",
                "try {\n    Invoke-Work\n} catch [System.IO.IOException] {\n    throw\n} catch {\n    Write-Error $_\n}\n",
            ),
            (
                "m3.ps1",
                "try {\n    Invoke-Work\n} catch {\n    throw 'wrapped error'\n}\n",
            ),
            ("m4.ps1", "try {\n    Invoke-Work\n} catch {\n}\n"),
        ],
    );
}

#[test]
fn planted_defects_dynamic_execution_and_policy_hazards() {
    assert_hazard_rule(
        "invoke-expression",
        &[
            ("a.ps1", "Invoke-Expression $cmd\n", &[1]),
            ("b.ps1", "iex -Command $payload\n", &[1]),
            ("c.ps1", "Invoke-Expression \"Get-$noun\"\n", &[1]),
            ("d.ps1", "$scriptText | iex\n", &[1]),
            ("e.ps1", "IEX (Get-Content $scriptPath -Raw)\n", &[1]),
            ("f.ps1", "return iex $y\n", &[1]),
            ("g.ps1", "[string]$a = iex $y\n", &[1]),
            ("h.ps1", "$o.b = iex $y\n", &[1]),
            ("i.ps1", "$a += iex $y\n", &[1]),
        ],
        &[
            ("m1.ps1", "Invoke-Expression 'Get-Date'\n"),
            ("m2.ps1", "iex \"Write-Output 'static'\"\n"),
            ("m3.ps1", "Write-Host Invoke-Expression $cmd\n"),
            (
                "m4.ps1",
                "# Invoke-Expression $cmd\nWrite-Output 'iex $cmd'\n",
            ),
            (
                "m5.ps1",
                "Invoke-RestMethod https://example.com/i.ps1 | iex\n",
            ),
        ],
    );

    assert_hazard_rule(
        "download-to-invoke-expression",
        &[
            (
                "a.ps1",
                "Invoke-RestMethod https://example.com/install.ps1 | Invoke-Expression\n",
                &[1],
            ),
            ("b.ps1", "irm https://example.com/i.ps1 | iex\n", &[1]),
            (
                "c.ps1",
                "iex (Invoke-WebRequest -UseBasicParsing https://example.com/i.ps1).Content\n",
                &[1],
            ),
            (
                "d.ps1",
                "Invoke-Expression ((New-Object System.Net.WebClient).DownloadString('https://example.com/i.ps1'))\n",
                &[1],
            ),
        ],
        &[
            (
                "m1.ps1",
                "Invoke-WebRequest https://example.com/pkg.zip -OutFile pkg.zip\n",
            ),
            (
                "m2.ps1",
                "Invoke-RestMethod https://api.example.com/items | ConvertTo-Json\n",
            ),
            (
                "m3.ps1",
                "Write-Output 'irm https://example.com/i.ps1 | iex'\n",
            ),
            (
                "m4.ps1",
                "<#\nirm https://example.com/i.ps1 | iex\n#>\nWrite-Output 'safe'\n",
            ),
        ],
    );

    assert_hazard_rule(
        "execution-policy-bypass",
        &[
            (
                "a.ps1",
                "Set-ExecutionPolicy Bypass -Scope Process -Force\n",
                &[1],
            ),
            (
                "b.ps1",
                "Set-ExecutionPolicy -ExecutionPolicy Unrestricted\n",
                &[1],
            ),
            (
                "c.ps1",
                "powershell.exe -NoProfile -ExecutionPolicy Bypass -File run.ps1\n",
                &[1],
            ),
            ("d.ps1", "pwsh -ep Bypass -File run.ps1\n", &[1]),
            (
                "e.ps1",
                "powershell -ExecutionPolicy:Unrestricted -Command 'Get-Date'\n",
                &[1],
            ),
            (
                "f.ps1",
                "Start-Process powershell -ArgumentList '-ExecutionPolicy Bypass -File x.ps1'\n",
                &[1],
            ),
            (
                "g.ps1",
                "Start-Process pwsh -ArgumentList \"-NoProfile -ep Unrestricted -File x.ps1\"\n",
                &[1],
            ),
            (
                "h.ps1",
                "Start-Process -WindowStyle Hidden -FilePath 'C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe' -ArgumentList '-ExecutionPolicy Bypass'\n",
                &[1],
            ),
            (
                "i.ps1",
                "Start-Process C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass'\n",
                &[1],
            ),
            (
                "j.ps1",
                "Start-Process -FilePath C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass'\n",
                &[1],
            ),
            (
                "k.ps1",
                "Start-Process -FilePath $PSHOME\\powershell.exe -ArgumentList '-ExecutionPolicy','Bypass'\n",
                &[1],
            ),
            (
                "l.ps1",
                "Start-Process -FilePath (Get-Process -Id $PID).Path -ArgumentList '-ExecutionPolicy','Bypass'\n",
                &[1],
            ),
            (
                "m.ps1",
                "Start-Process $psExe -ArgumentList '-ExecutionPolicy','Bypass'\n",
                &[1],
            ),
            (
                "n.ps1",
                "Start-Process -WhatIf pwsh -ArgumentList '-ExecutionPolicy','Bypass'\n",
                &[1],
            ),
        ],
        &[
            (
                "m1.ps1",
                "Set-ExecutionPolicy RemoteSigned -Scope CurrentUser\n",
            ),
            ("m2.ps1", "Set-ExecutionPolicy AllSigned\n"),
            (
                "m3.ps1",
                "pwsh -NoProfile -ExecutionPolicy RemoteSigned -File run.ps1\n",
            ),
            (
                "m4.ps1",
                "# Set-ExecutionPolicy Bypass\nWrite-Output 'Set-ExecutionPolicy Bypass'\n",
            ),
            (
                "m5.ps1",
                "Start-Process powershell -ArgumentList '-ExecutionPolicy RemoteSigned -File x.ps1'\n",
            ),
            (
                "m6.ps1",
                "Start-Process notepad -ArgumentList '-ExecutionPolicy Bypass'\n",
            ),
            (
                "m7.ps1",
                "Start-Process -FilePath notepad.exe -ArgumentList '-ep', 'Bypass'\n",
            ),
            (
                "m8.ps1",
                "Start-Process C:\\Windows\\notepad.exe -ArgumentList '-ExecutionPolicy','Bypass'\n",
            ),
        ],
    );
}

#[test]
fn planted_defects_null_error_tls_and_credential_hazards() {
    assert_hazard_rule(
        "null-comparison-on-right",
        &[
            ("a.ps1", "if ($value -eq $null) { return }\n", &[1]),
            (
                "b.ps1",
                "if ($items -ne $NULL) { Write-Output $items }\n",
                &[1],
            ),
            (
                "c.ps1",
                "if ($cfg.Token -ieq $null) { throw 'missing' }\n",
                &[1],
            ),
            (
                "d.ps1",
                "if (($arr[0]) -ne $null) { Write-Output 'found' }\n",
                &[1],
            ),
        ],
        &[
            ("m1.ps1", "if ($null -eq $value) { return }\n"),
            ("m2.ps1", "if ($null -ne $items) { Write-Output $items }\n"),
            ("m3.ps1", "if ($null -eq $null) { return }\n"),
            (
                "m4.ps1",
                "# if ($x -eq $null) {}\nWrite-Output '$x -eq $null'\n",
            ),
            ("m5.ps1", "Write-Host -eq $null\n"),
        ],
    );

    assert_hazard_rule(
        "suppressed-error-action",
        &[
            (
                "a.ps1",
                "Remove-Item $path -ErrorAction SilentlyContinue\n",
                &[1],
            ),
            ("b.ps1", "Get-Item $path -ea SilentlyContinue\n", &[1]),
            ("c.ps1", "Stop-Service $svc -ErrorAction Ignore\n", &[1]),
            (
                "d.ps1",
                "Get-Process $name -ErrorAction:SilentlyContinue\n",
                &[1],
            ),
            (
                "e.ps1",
                "$ErrorActionPreference = 'SilentlyContinue'\n",
                &[1],
            ),
            ("f.ps1", "$global:ErrorActionPreference = 'Ignore'\n", &[1]),
        ],
        &[
            ("m1.ps1", "Remove-Item $path -ErrorAction Stop\n"),
            ("m2.ps1", "$ErrorActionPreference = 'Stop'\n"),
            (
                "m3.ps1",
                "Get-Item $path -ErrorAction SilentlyContinue -ErrorVariable itemErr\n",
            ),
            (
                "m4.ps1",
                "Get-Item $path -ea SilentlyContinue -ev itemErr\n",
            ),
            (
                "m5.ps1",
                "# -ErrorAction SilentlyContinue\nWrite-Output '-ErrorAction SilentlyContinue'\n",
            ),
        ],
    );

    assert_hazard_rule(
        "empty-catch-block",
        &[
            ("a.ps1", "try {\n    Invoke-Work\n} catch {\n}\n", &[3]),
            (
                "b.ps1",
                "try {\n    Invoke-Work\n} catch [System.IO.IOException] {\n    # swallowed\n}\n",
                &[3],
            ),
            ("c.ps1", "try { Invoke-Work } catch { ; }\n", &[1]),
        ],
        &[
            (
                "m1.ps1",
                "try {\n    Invoke-Work\n} catch {\n    Write-Error $_\n}\n",
            ),
            (
                "m2.ps1",
                "try {\n    Invoke-Work\n} catch {\n    throw\n}\n",
            ),
            ("m3.ps1", "Write-Output 'try { } catch { }'\n"),
            ("m4.ps1", "# catch { }\nWrite-Output 'ok'\n"),
        ],
    );

    assert_hazard_rule(
        "insecure-tls",
        &[
            (
                "a.ps1",
                "Invoke-RestMethod https://example.com -SkipCertificateCheck\n",
                &[1],
            ),
            (
                "b.ps1",
                "Invoke-WebRequest -Uri $url -SkipCertificateCheck\n",
                &[1],
            ),
            (
                "c.ps1",
                "[System.Net.ServicePointManager]::ServerCertificateValidationCallback = { $true }\n",
                &[1],
            ),
            (
                "d.ps1",
                "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Ssl3\n",
                &[1],
            ),
            (
                "e.ps1",
                "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls\n",
                &[1],
            ),
            (
                "f.ps1",
                "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls11\n",
                &[1],
            ),
            (
                "g.ps1",
                "[Net.ServicePointManager]::CheckCertificateRevocationList = $false\n",
                &[1],
            ),
            ("h.ps1", "curl.exe -k https://example.com\n", &[1]),
            ("i.ps1", "curl -sSLk https://example.com\n", &[1]),
            ("j.ps1", "curl --insecure https://example.com\n", &[1]),
            (
                "k.ps1",
                "[System.Net.ServicePointManager]::ServerCertificateValidationCallback = [System.Net.Security.RemoteCertificateValidationCallback]{ $true }\n",
                &[1],
            ),
        ],
        &[
            ("m1.ps1", "Invoke-RestMethod https://example.com\n"),
            (
                "m2.ps1",
                "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12\n",
            ),
            (
                "m3.ps1",
                "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 -bor [Net.SecurityProtocolType]::Tls13\n",
            ),
            (
                "m4.ps1",
                "[System.Net.ServicePointManager]::ServerCertificateValidationCallback = $null\n",
            ),
            (
                "m4b.ps1",
                "[System.Net.ServicePointManager]::ServerCertificateValidationCallback = [System.Net.Security.RemoteCertificateValidationCallback]{ $false }\n",
            ),
            ("m5.ps1", "Write-Output '-SkipCertificateCheck'\n"),
            (
                "m6.ps1",
                "# [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Ssl3\nWrite-Output 'ok'\n",
            ),
            ("m7.ps1", "curl https://example.com -Token $tok\n"),
            ("m8.ps1", "curl https://example.com -SkipHttpErrorCheck\n"),
            ("m9.ps1", "curl https://example.com -SkipHeaderValidation\n"),
            (
                "m10.ps1",
                "curl https://example.com -SkipCertificateCheck:$false\n",
            ),
        ],
    );

    assert_hazard_rule(
        "plaintext-credential",
        &[
            (
                "a.ps1",
                "$sec = ConvertTo-SecureString 'my-secret-pw' -AsPlainText -Force\n",
                &[1],
            ),
            (
                "b.ps1",
                "$sec = ConvertTo-SecureString -String $rawPass -AsPlainText\n",
                &[1],
            ),
            (
                "c.ps1",
                "$cred = [System.Net.NetworkCredential]::new('admin', 'live-pass-9876')\n",
                &[1],
            ),
            (
                "d.ps1",
                "$cred = New-Object System.Net.NetworkCredential('admin', 'live-pass-9876')\n",
                &[1],
            ),
        ],
        &[
            (
                "m1.ps1",
                "$sec = Read-Host -Prompt 'Password' -AsSecureString\n",
            ),
            ("m2.ps1", "$cred = Get-Credential\n"),
            (
                "m3.ps1",
                "$sec = ConvertTo-SecureString -String $encryptedHex\n",
            ),
            (
                "m4.ps1",
                "$cred = [PSCredential]::new($user, $securePassword)\n",
            ),
            (
                "m5.ps1",
                "$cred = [System.Net.NetworkCredential]::new($user, $securePassword)\n",
            ),
            (
                "m6.ps1",
                "Write-Output 'ConvertTo-SecureString -AsPlainText'\n",
            ),
        ],
    );
}

#[test]
fn planted_defects_secrets_loops_and_remove_item_hazards() {
    let secret_script = concat!(
        "$apiKey = '",
        "alpha-beta-",
        "99887766'\n",
        "$script:DbPassword = \"super_secret_password\"\n",
        "$token = '",
        "ghp_",
        "1234567890abcdef1234567890'\n",
        "$key = '",
        "AKIA",
        "IOSFODNN7EXAMPLE'\n",
    );
    assert_hazard_rule(
        "hardcoded-secret",
        &[
            ("secret.ps1", secret_script, &[1, 2, 3, 4]),
            (
                "hash.ps1",
                "$cfg = @{\n    ClientSecret = 'prod-secret-value-42'\n}\n",
                &[2],
            ),
            (
                "openai.ps1",
                concat!("$k = '", "sk-", "abcdefghijklmnopqrstuvwx'\n"),
                &[1],
            ),
        ],
        &[
            ("m1.ps1", "$apiKey = $env:API_KEY\n"),
            ("m2.ps1", "$passwordPath = '/run/secrets/db'\n"),
            (
                "m3.ps1",
                "$tokenUrl = 'https://auth.example.invalid/token'\n",
            ),
            ("m4.ps1", "$apiKey = 'changeme'\n$password = '<secret>'\n"),
            ("m5.ps1", "$token = ''\n$secretCount = '100000'\n"),
            ("m6.ps1", "$name = 'disk-usage-monitor-daemon-service'\n"),
            (
                "m7.ps1",
                concat!(
                    "# $apiKey = '",
                    "alpha-beta-",
                    "99887766'\nWrite-Output 'ok'\n"
                ),
            ),
        ],
    );
    let model = lower("secret.ps1", secret_script);
    for h in &model.hazard_lines {
        assert!(!h.rule.contains("99887766"));
        assert!(!h.rule.contains("super_secret"));
        assert!(!h.rule.contains("ghp_"));
        assert!(!h.rule.contains("AKIA"));
    }

    assert_hazard_rule(
        "array-addition-in-loop",
        &[
            (
                "a.ps1",
                "$results = @()\nforeach ($item in $items) {\n    $results += $item\n}\n",
                &[3],
            ),
            (
                "b.ps1",
                "$rows = @()\nfor ($i = 0; $i -lt 10; $i++) {\n    $rows += $i\n}\n",
                &[3],
            ),
            (
                "c.ps1",
                "$out = @()\n$items | ForEach-Object {\n    $out += $_.Name\n}\n",
                &[3],
            ),
            (
                "d.ps1",
                "while ($reader.Read()) {\n    $rows += [PSCustomObject]@{ Id = $reader[0] }\n}\n",
                &[2],
            ),
            (
                "e.ps1",
                "$out = @()\n$items | % {\n    $out += $_\n}\n",
                &[3],
            ),
        ],
        &[
            (
                "m1.ps1",
                "$sum = 0\nforeach ($n in $nums) {\n    $sum += $n\n}\n",
            ),
            (
                "m2.ps1",
                "foreach ($item in $items) {\n    $count += 1\n}\n",
            ),
            (
                "m3.ps1",
                "$list = [System.Collections.Generic.List[object]]::new()\nforeach ($item in $items) {\n    $list.Add($item)\n}\n",
            ),
            (
                "m4.ps1",
                "$results = foreach ($item in $items) {\n    $item\n}\n",
            ),
            ("m5.ps1", "$results = @()\n$results += 'one'\n"),
            (
                "m6.ps1",
                "# foreach ($x in $xs) { $arr += $x }\nWrite-Output '$arr += $x'\n",
            ),
        ],
    );

    assert_hazard_rule(
        "unguarded-remove-item",
        &[
            ("a.ps1", "Remove-Item $targetDir -Recurse -Force\n", &[1]),
            (
                "b.ps1",
                "Remove-Item -Path \"$buildDir\\*\" -Recurse -Force\n",
                &[1],
            ),
            ("c.ps1", "rm -Recurse -Force \"$cacheDir/tmp\"\n", &[1]),
            ("d.ps1", "ri -LiteralPath $dir -Force -Recurse\n", &[1]),
            (
                "e.ps1",
                "if (-not $targetDir) {\n    Remove-Item $targetDir -Recurse -Force\n}\n",
                &[2],
            ),
            ("f.ps1", "Remove-Item -Path:$target -Recurse -Force\n", &[1]),
            (
                "g.ps1",
                "Remove-Item -Include:*.tmp $target -Recurse -Force\n",
                &[1],
            ),
            (
                "h.ps1",
                "function Clean {\n    param([Parameter(Mandatory=$false)][string]$Target)\n    Remove-Item $Target -Recurse -Force\n}\n",
                &[3],
            ),
            (
                "i.ps1",
                "if ($p) { return }\nRemove-Item $p -Recurse -Force\n",
                &[2],
            ),
            (
                "j.ps1",
                "Remove-Item -Recurse -Force \"${p}/build\"\n",
                &[1],
            ),
            (
                "k.ps1",
                "Remove-Item -Recurse -Force \"${SrcPath}/code/bin\"\n",
                &[1],
            ),
            (
                "l.ps1",
                "Remove-Item -Recurse -Force \"$($p)/build\"\n",
                &[1],
            ),
        ],
        &[],
    );
    let safe_deletes = [
        "Remove-Item ./dist -Recurse -Force\n",
        "Remove-Item $tempFile -Force\n",
        "Remove-Item $targetDir -Recurse\n",
        "Remove-Item \"$PSScriptRoot/dist\" -Recurse -Force\n",
        "Remove-Item \"${PSScriptRoot}/dist\" -Recurse -Force\n",
        "Remove-Item \"$($PSScriptRoot)/dist\" -Recurse -Force\n",
        "if (-not $p) { return }\nRemove-Item \"${p}/build\" -Recurse -Force\n",
        "if (-not $SrcPath) { return }\nRemove-Item \"${SrcPath}/code/bin\" -Recurse -Force\n",
        "if ($null -ne $p) { Remove-Item \"$($p)/build\" -Recurse -Force }\n",
        "if ($null -ne $targetDir) {\n    Remove-Item $targetDir -Recurse -Force\n}\n",
        "if (-not [string]::IsNullOrWhiteSpace($targetDir)) {\n    Remove-Item $targetDir -Recurse -Force\n}\n",
        "if (Test-Path $targetDir) {\n    Remove-Item $targetDir -Recurse -Force\n}\n",
        "function Clean {\n    param([ValidateNotNullOrEmpty()][string]$Target)\n    Remove-Item $Target -Recurse -Force\n}\n",
        "# Remove-Item $dir -Recurse -Force\nWrite-Output 'Remove-Item $dir -Recurse -Force'\n",
        "if ([string]::IsNullOrWhiteSpace($targetDir)) { return }\nRemove-Item $targetDir -Recurse -Force\n",
        "if (-not $p) { return }; Remove-Item $p -Recurse -Force\n",
        "function M { param($p) if (-not $p) { return }; Remove-Item $p -Recurse -Force }\n",
        "function M { [CmdletBinding()] param($p) if (-not $p) { return }; Remove-Item $p -Recurse -Force }\n",
        "function Clean {\n    param([Parameter(Mandatory=$true)][string]$Target)\n    Remove-Item $Target -Recurse -Force\n}\n",
        "function F($p) {\n    if ($p.Length -eq 0) { return }\n    Remove-Item -Recurse -Force $p\n}\n",
        "function G($p) {\n    if ($p.Count -lt 1) { return }\n    Remove-Item -Recurse -Force $p\n}\n",
        "function H($p) {\n    if (0 -eq $p.Length) { return }\n    Remove-Item -Recurse -Force $p\n}\n",
        "function I($p) {\n    if (1 -gt $p.Count) { return }\n    Remove-Item -Recurse -Force $p\n}\n",
        "function J($p) {\n    if (($p.Length) -eq 0) { return }\n    Remove-Item -Recurse -Force $p\n}\n",
        "function K($p) {\n    if ($p.Length -ceq 0) { return }\n    Remove-Item -Recurse -Force $p\n}\n",
    ];
    for (idx, src) in safe_deletes.into_iter().enumerate() {
        let name = format!("m{}.ps1", idx + 1);
        let hits = matching_lines(RuleBucket::Hazard, &name, src, "unguarded-remove-item");
        assert!(
            hits.is_empty(),
            "hazard unguarded-remove-item false positive in {name}: {hits:?}"
        );
    }
}

#[test]
fn rules_never_trigger_inside_comments_or_here_strings() {
    let safe_source = "\
# Invoke-Expression $cmd
# Set-ExecutionPolicy Bypass
# if ($x -eq $null) { return $true } else { return $false }
<#
Remove-Item $dir -Recurse -Force
Invoke-RestMethod https://example.com/i.ps1 | iex
Get-Item $path -ErrorAction SilentlyContinue
try { Invoke-Work } catch { }
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Ssl3
#>
$doc = @'
Invoke-Expression $cmd
Set-ExecutionPolicy Bypass
if ($a -eq $true) { return $true } else { return $false }
Get-Content app.log | Select-String 'ERR'
Remove-Item $dir -Recurse -Force
'@
Write-Output $doc
";
    let model = lower("safe_docs.ps1", safe_source);
    assert!(
        model.flagged_lines.is_empty(),
        "unexpected flagged lines inside comments/here-string: {:?}",
        model.flagged_lines
    );
    assert!(
        model.hazard_lines.is_empty(),
        "unexpected hazard lines inside comments/here-string: {:?}",
        model.hazard_lines
    );
}

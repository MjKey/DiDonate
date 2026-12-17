use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use donate_core::BankCode;
use rustls_pki_types::{CertificateDer, ServerName, UnixTime};
use serde::Serialize;
use webpki::{anchor_from_trusted_cert, EndEntityCert, KeyUsage, ALL_VERIFICATION_ALGS};

const ROOT_CA_CER_BYTES: &[u8] = include_bytes!("../certs/Russian_Trusted_Root_CA.cer");
const SUB_CA_CER_BYTES: &[u8] = include_bytes!("../certs/Russian_Trusted_Sub_CA.cer");
const SUB_CA_2024_CER_BYTES: &[u8] = include_bytes!("../certs/Russian_Trusted_Sub_CA_2024.cer");

const ROOT_CA_THUMBPRINT: &str = "8ff915ccab7bc16f8c5c8099d53e0e115b3aec2f";
const SUB_CA_THUMBPRINT: &str = "335d43f53451b781535ff3882df713d3c14f8a01";
const SUB_CA_2024_THUMBPRINT: &str = "6741ab02cf6598c09652dc34d2dc095904e32b52";

#[derive(Debug, Clone, Serialize)]
pub struct RussianCaStatus {
    pub root_installed: bool,
    pub sub_installed: bool,
    pub sub_2024_installed: bool,
    pub all_installed: bool,
    pub platform_supported: bool,
    pub details: String,
}

pub fn pem_to_der(pem: &str) -> Result<Vec<u8>, String> {
    let mut b64 = String::with_capacity(pem.len());
    let mut in_block = false;
    for line in pem.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("-----BEGIN ") {
            in_block = true;
            continue;
        }
        if trimmed.starts_with("-----END ") {
            break;
        }
        if in_block && !trimmed.is_empty() {
            b64.push_str(trimmed);
        }
    }
    if b64.is_empty() {
        return Err("Сертификат в формате PEM не содержит данных".to_owned());
    }
    STANDARD
        .decode(b64.as_bytes())
        .map_err(|err| format!("Ошибка декодирования PEM: {err}"))
}

pub fn cert_bytes_to_der(raw: &[u8]) -> Result<Vec<u8>, String> {
    if let Ok(text) = std::str::from_utf8(raw) {
        if text.contains("-----BEGIN ") {
            return pem_to_der(text);
        }
    }
    if raw.is_empty() {
        return Err("Файл сертификата пуст".to_owned());
    }
    Ok(raw.to_vec())
}

/// Cryptographically verifies a TLS server certificate chain against the bundled
/// official `Russian Trusted Root CA`, including hostname and validity period checks.
pub fn verify_chain_against_russian_root(
    leaf_der: &[u8],
    extra_intermediates_der: &[Vec<u8>],
    host: &str,
    now_unix: u64,
) -> bool {
    let Ok(root_der_bytes) = cert_bytes_to_der(ROOT_CA_CER_BYTES) else {
        return false;
    };
    let root_der = CertificateDer::from(root_der_bytes);
    let Ok(anchor) = anchor_from_trusted_cert(&root_der) else {
        return false;
    };
    let trust_anchors = [anchor];

    let mut intermediates: Vec<CertificateDer<'_>> = extra_intermediates_der
        .iter()
        .map(|bytes| CertificateDer::from(bytes.as_slice()))
        .collect();

    let sub_der_bytes = cert_bytes_to_der(SUB_CA_CER_BYTES).ok();
    let sub_2024_der_bytes = cert_bytes_to_der(SUB_CA_2024_CER_BYTES).ok();
    if let Some(ref bytes) = sub_der_bytes {
        intermediates.push(CertificateDer::from(bytes.as_slice()));
    }
    if let Some(ref bytes) = sub_2024_der_bytes {
        intermediates.push(CertificateDer::from(bytes.as_slice()));
    }

    let leaf_cert_der = CertificateDer::from(leaf_der);
    let Ok(end_entity) = EndEntityCert::try_from(&leaf_cert_der) else {
        return false;
    };
    let Ok(server_name) = ServerName::try_from(host) else {
        return false;
    };

    let now = UnixTime::since_unix_epoch(Duration::from_secs(now_unix));
    if end_entity
        .verify_for_usage(
            ALL_VERIFICATION_ALGS,
            &trust_anchors,
            &intermediates,
            now,
            KeyUsage::server_auth(),
            None,
            None,
        )
        .is_err()
    {
        return false;
    }

    end_entity
        .verify_is_valid_for_subject_name(&server_name)
        .is_ok()
}

fn current_unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(target_os = "windows")]
pub fn attach_webview2_cert_handler(
    window: &tauri::WebviewWindow,
    bank: BankCode,
    custom_host: Option<String>,
    dev_mode: bool,
) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_14, COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_ALWAYS_ALLOW,
        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID,
        COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN,
    };
    use webview2_com::{take_pwstr, ServerCertificateErrorDetectedEventHandler};
    use windows_core::{Interface, PWSTR};

    let _ = window.with_webview(move |webview| unsafe {
        let Ok(core) = webview.controller().CoreWebView2() else {
            return;
        };
        let Ok(core14) = core.cast::<ICoreWebView2_14>() else {
            return;
        };

        let handler =
            ServerCertificateErrorDetectedEventHandler::create(Box::new(move |_sender, args| {
                let Some(args) = args else {
                    return Ok(());
                };

                let mut status = COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN;
                if args.ErrorStatus(&mut status).is_err()
                    || status != COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID
                {
                    return Ok(());
                }

                let mut uri_pwstr = PWSTR::null();
                if args.RequestUri(&mut uri_pwstr).is_err() {
                    return Ok(());
                }
                let uri = take_pwstr(uri_pwstr);
                if !dev_mode && !bank_adapters::is_url_allowed(bank, &uri, custom_host.as_deref()) {
                    return Ok(());
                }

                let Ok(parsed_uri) = tauri::Url::parse(&uri) else {
                    return Ok(());
                };
                let Some(host) = parsed_uri.host_str() else {
                    return Ok(());
                };

                let Ok(cert) = args.ServerCertificate() else {
                    return Ok(());
                };

                let mut leaf_pem_pwstr = PWSTR::null();
                if cert.ToPemEncoding(&mut leaf_pem_pwstr).is_err() {
                    return Ok(());
                }
                let leaf_pem = take_pwstr(leaf_pem_pwstr);
                let Ok(leaf_der) = pem_to_der(&leaf_pem) else {
                    return Ok(());
                };

                let mut extra_intermediates = Vec::new();
                if let Ok(chain) = cert.PemEncodedIssuerCertificateChain() {
                    let mut count = 0u32;
                    if chain.Count(&mut count).is_ok() {
                        for idx in 0..count {
                            let mut item_pwstr = PWSTR::null();
                            if chain.GetValueAtIndex(idx, &mut item_pwstr).is_ok() {
                                let item_pem = take_pwstr(item_pwstr);
                                if let Ok(der) = pem_to_der(&item_pem) {
                                    extra_intermediates.push(der);
                                }
                            }
                        }
                    }
                }

                if verify_chain_against_russian_root(
                    &leaf_der,
                    &extra_intermediates,
                    host,
                    current_unix_seconds(),
                ) {
                    let _ =
                        args.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_ALWAYS_ALLOW);
                }
                Ok(())
            }));

        let mut token = 0i64;
        let _ = core14.add_ServerCertificateErrorDetected(&handler, &mut token);
    });
}

#[cfg(not(target_os = "windows"))]
pub fn attach_webview2_cert_handler(
    window: &tauri::WebviewWindow,
    bank: BankCode,
    custom_host: Option<String>,
    dev_mode: bool,
) {
    let _ = (window, bank, custom_host, dev_mode);
}

#[cfg(target_os = "windows")]
fn run_certutil_hidden(args: &[&str]) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let output = std::process::Command::new("certutil")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|err| format!("Не удалось запустить certutil: {err}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    if output.status.success() {
        Ok(stdout)
    } else {
        let msg = if stderr.trim().is_empty() {
            stdout
        } else {
            stderr
        };
        Err(msg.trim().to_owned())
    }
}

#[cfg(target_os = "windows")]
fn store_contains_thumbprint(store_user: bool, store_name: &str, thumbprint_hex: &str) -> bool {
    let args: Vec<&str> = if store_user {
        vec!["-user", "-store", store_name]
    } else {
        vec!["-store", store_name]
    };
    let Ok(out) = run_certutil_hidden(&args) else {
        return false;
    };
    let normalized: String = out
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(|c| c.to_lowercase())
        .collect();
    normalized.contains(thumbprint_hex)
}

#[cfg(target_os = "windows")]
fn query_windows_ca_status() -> RussianCaStatus {
    let root_installed = store_contains_thumbprint(true, "Root", ROOT_CA_THUMBPRINT)
        || store_contains_thumbprint(false, "Root", ROOT_CA_THUMBPRINT);
    let sub_installed = store_contains_thumbprint(true, "CA", SUB_CA_THUMBPRINT)
        || store_contains_thumbprint(false, "CA", SUB_CA_THUMBPRINT);
    let sub_2024_installed = store_contains_thumbprint(true, "CA", SUB_CA_2024_THUMBPRINT)
        || store_contains_thumbprint(false, "CA", SUB_CA_2024_THUMBPRINT);
    let all_installed = root_installed && sub_installed && sub_2024_installed;

    let details = if all_installed {
        "Сертификаты Минцифры установлены в хранилище Windows — банки открываются и в DiDonate, и в браузере."
            .to_owned()
    } else {
        "Окна банков в DiDonate уже доверяют сертификатам Минцифры автоматически. При желании установите их в Windows для Chrome и Edge."
            .to_owned()
    };

    RussianCaStatus {
        root_installed,
        sub_installed,
        sub_2024_installed,
        all_installed,
        platform_supported: true,
        details,
    }
}

#[cfg(not(target_os = "windows"))]
fn query_windows_ca_status() -> RussianCaStatus {
    RussianCaStatus {
        root_installed: false,
        sub_installed: false,
        sub_2024_installed: false,
        all_installed: false,
        platform_supported: false,
        details: "Установка сертификатов в хранилище поддерживается только на Windows.".to_owned(),
    }
}

#[tauri::command]
pub fn certs_get_russian_ca_status() -> RussianCaStatus {
    query_windows_ca_status()
}

#[tauri::command]
pub async fn certs_install_russian_ca() -> Result<RussianCaStatus, String> {
    #[cfg(not(target_os = "windows"))]
    {
        Err("Установка сертификатов Минцифры поддерживается только на Windows".to_owned())
    }

    #[cfg(target_os = "windows")]
    {
        tokio::task::spawn_blocking(|| {
            let temp_dir = std::env::temp_dir().join("didonate-russian-ca");
            std::fs::create_dir_all(&temp_dir)
                .map_err(|err| format!("Не удалось создать временную папку: {err}"))?;

            let root_path = temp_dir.join("Russian_Trusted_Root_CA.cer");
            let sub_path = temp_dir.join("Russian_Trusted_Sub_CA.cer");
            let sub_2024_path = temp_dir.join("Russian_Trusted_Sub_CA_2024.cer");

            let write_result = (|| -> Result<(), String> {
                std::fs::write(&root_path, ROOT_CA_CER_BYTES)
                    .map_err(|e| format!("Ошибка записи Root CA: {e}"))?;
                std::fs::write(&sub_path, SUB_CA_CER_BYTES)
                    .map_err(|e| format!("Ошибка записи Sub CA: {e}"))?;
                std::fs::write(&sub_2024_path, SUB_CA_2024_CER_BYTES)
                    .map_err(|e| format!("Ошибка записи Sub CA 2024: {e}"))?;

                let root_str = root_path.to_string_lossy().into_owned();
                let sub_str = sub_path.to_string_lossy().into_owned();
                let sub_2024_str = sub_2024_path.to_string_lossy().into_owned();

                run_certutil_hidden(&["-user", "-addstore", "Root", &root_str]).map_err(|err| {
                    format!(
                        "Не удалось установить корневой сертификат Минцифры (возможно, запрос Windows был отклонён): {err}"
                    )
                })?;
                run_certutil_hidden(&["-user", "-addstore", "CA", &sub_str]).map_err(|err| {
                    format!("Не удалось установить промежуточный сертификат Минцифры: {err}")
                })?;
                run_certutil_hidden(&["-user", "-addstore", "CA", &sub_2024_str]).map_err(
                    |err| {
                        format!(
                            "Не удалось установить промежуточный сертификат Минцифры (2024): {err}"
                        )
                    },
                )?;
                Ok(())
            })();

            let _ = std::fs::remove_dir_all(&temp_dir);
            write_result?;
            Ok(query_windows_ca_status())
        })
        .await
        .map_err(|err| format!("Ошибка задачи установки сертификатов: {err}"))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_SBER_LEAF_PEM: &str = "-----BEGIN CERTIFICATE-----
MIIIOzCCBiOgAwIBAgIQQ2NYA72XTO251lizIbtP3DANBgkqhkiG9w0BAQsFADBv
MQswCQYDVQQGEwJSVTE/MD0GA1UECgw2VGhlIE1pbmlzdHJ5IG9mIERpZ2l0YWwg
RGV2ZWxvcG1lbnQgYW5kIENvbW11bmljYXRpb25zMR8wHQYDVQQDDBZSdXNzaWFu
IFRydXN0ZWQgU3ViIENBMB4XDTI2MTAwOTEzMTIzM1oXDTI3MTAwOTEzMTIzM1ow
gb0xCzAJBgNVBAYTAlJVMQ8wDQYDVQQHDAZNb3Njb3cxGzAZBgNVBAoMElNiZXJi
YW5rIG9mIFJ1c3NpYTESMBAGA1UECAwJNzcgTW9zY293MR0wGwYDVQQDDBQqLm9u
bGluZS5zYmVyYmFuay5ydTEcMBoGA1UECQwTVmF2aWxvdmEgc3RyZWV0LCAxOTEY
MBYGBSqFA2QBEg0xMDI3NzAwMTMyMTk1MRUwEwYFKoUDZAQSCjc3MDcwODM4OTMw
ggEiMA0GCSqGSIb3DQEBAQUAA4IBDwAwggEKAoIBAQDm35UI02e4YgqYdha0wXs8
tAqcsw4DxVg8Nh/J5KKAdf4dKmbNPbK54H/IMqvcL4te+fQ2SLQgnrvceba31Pdt
XvD6jIZSg4d6t6vemF1RPg49/6guJxzmiXnaweHj+YBoLPoFowyxgqtx5XVe3PUD
cmB/QPL5SUPjDXWO2fmNJkLVoedUZJr1TAwv6wc2WM9rvkirL7Lun23RZREkH8yE
0Fu04eB7Legt69HQZQMopkjEqMT/ZT0eQTmIA3pCAc1SS7nS68TuZnQLyxbwdaRH
lV56ZxNi8EMUWtO76/cm8RKoGHtzOimt2Glr+QT+QMdGoS/i6tkOzXmlOOxHt7gT
AgMBAAGjggOCMIIDfjAdBgNVHQ4EFgQUYjQb9HdFIQfx1JfxKqQ4mPR5vkowHwYD
VR0jBBgwFoAUdz3ZOa9Cvdxbynbq7v3OPmEpMF8wCwYDVR0PBAQDAgOoMBMGA1Ud
JQQMMAoGCCsGAQUFBwMBMDMGA1UdEQQsMCqCFCoub25saW5lLnNiZXJiYW5rLnJ1
ghJvbmxpbmUuc2JlcmJhbmsucnUwgYsGA1UdHwSBgzCBgDA8oDqgOIY2aHR0cDov
L251Yy1jZHAudm9za2hvZC5ydS9jZHAvc3ViY2Ffc3NsX3JzYTIwMjRfb3YuY3Js
MECgPqA8hjpodHRwOi8vbnVjLWNkcC5kaWdpdGFsLmdvdi5ydS9jZHAvc3ViY2Ff
c3NsX3JzYTIwMjRfb3YuY3JsMIG+BggrBgEFBQcBAQSBsTCBrjA/BggrBgEFBQcw
AoYzaHR0cDovL251Yy1jZHAudm9za2hvZC5ydS9jZHAvc3ViY2Ffc3NsX3JzYTIw
MjQuY3J0MEMGCCsGAQUFBzAChjdodHRwOi8vbnVjLWNkcC5kaWdpdGFsLmdvdi5y
dS9jZHAvc3ViY2Ffc3NsX3JzYTIwMjQuY3J0MCYGCCsGAQUFBzABhhpodHRwOi8v
bnVjLW9jc3Audm9za2hvZC5ydTATBgNVHSAEDDAKMAgGBmeBDAECAjCCAX8GCisG
AQQB1nkCBAIEggFvBIIBawFpAHcA1LN/8nNPJvHlUHXlhVtwT95xu30Fx1fT3OsT
f2JDrSQAAAGhIMtANAAABAMASDBGAiEA4gsmk5Kw9GYiL0V7+IoBmPTahXK/gCAu
T4uCkUpg034CIQCbnY7csZxMpea/108m1LZTs0qXWakHRFBZFbtoJBO82gB2ABrp
Fodm1/eKnLCG+MScPF3OuMmTAKmvS/+wmwdPgSwXAAABoSDLQEMAAAQDAEcwRQIh
ANAZOAjjAz8YoZdb0vvNt8be0JjDVcm3AYU/4S3sH74/AiABOBCPxL++4ATrkJm5
wJnCHLCrLbRJhbO27w5mud4StwB2AEyYoN279HWTZgw26GYmhxQJ+X54eE6Rnqlq
+BxTJ1zWAAABoSDLQDMAAAQDAEcwRQIhAKNKVkt+O9vjla1qaQhPD7tuPeD75lki
I8+VqbQ9cb3jAiB713clS0xuXn639TXQgoGX5Ji7fSpI7Ja3HCBoXvwkNTANBgkq
hkiG9w0BAQsFAAOCAgEAL2jHBp+CeDux9fx14D6yPbknMB420v/mtUvFs/9X9Ozb
HxB4jjZLviDxtYmGVVbB8AQXliqZMeyw5Ub+mTK7HxqZrEhtg8tYbJBcRarW+gSr
S+JJqZXYjiYm9eClUyBRK+aIIwiVgB8KEVUOWoJQh6FIfQMiaen6TAEb9BTEU004
NUzHp+IPoP4NKg5DDsABm7QkDCc8Pc/8z1Qy7Ckt08byQX1bUN1RorU4PKUtmnhH
vERAg0Uicuf4nPYWEwEHuiak9A5/gzNMM/oxG3ws+c5q66DzetdMn5lKLHKEeeqm
72PkZR/HtpUB6WHefZV0SKzuOXCCXhxobudCJawbzJMxCIPymBl2u2kw3uvqmQbt
LII24ubsWiLccm32btYrJIN2ppnYLRm1gvUQRTI5fuMNd0z7Dcz9Mgk86c/3RCMp
U+4OW7D76YWRbboTnO0iTRTwqESdT9IckquqNUqI0nAqwUU7w+mK3QJh4AqIydUS
vsjq22ASDbT6Iu29kHFvEHkIEtzGFU3HKRunchCPxSOuw+Uk3ZT/u2OhBxd0ln+j
G6htfSFOnTuUT3QTwi70Qn81ZfnPj/4T9scqvbcUol0TotrUE+w3KttpOV/0lJCs
bkerZWG2xnrkbZenhyiHEQKOf2/YTOK0SvDm+51bsXRIre091JTGSnfv84s/Aic=
-----END CERTIFICATE-----";

    #[test]
    fn bundled_certificates_decode_to_valid_der() {
        assert!(!cert_bytes_to_der(ROOT_CA_CER_BYTES).unwrap().is_empty());
        assert!(!cert_bytes_to_der(SUB_CA_CER_BYTES).unwrap().is_empty());
        assert!(!cert_bytes_to_der(SUB_CA_2024_CER_BYTES).unwrap().is_empty());
    }

    #[test]
    fn verifies_real_sberbank_chain_against_russian_root_and_rejects_mismatch() {
        let leaf_der = pem_to_der(SAMPLE_SBER_LEAF_PEM).unwrap();
        // 2026-12-17 UTC is inside [2026-10-09, 2027-10-09].
        let valid_ts = 1_797_500_000;
        assert!(verify_chain_against_russian_root(
            &leaf_der,
            &[],
            "online.sberbank.ru",
            valid_ts
        ));
        assert!(verify_chain_against_russian_root(
            &leaf_der,
            &[],
            "web4.online.sberbank.ru",
            valid_ts
        ));
        assert!(!verify_chain_against_russian_root(
            &leaf_der,
            &[],
            "evil.example.com",
            valid_ts
        ));
        // 2029-01-01 UTC is past certificate expiry.
        assert!(!verify_chain_against_russian_root(
            &leaf_der,
            &[],
            "online.sberbank.ru",
            1_861_920_000
        ));
    }
}

//! Zero-bloat in-app updater using Windows native WinHTTP (honors system proxy)
//! and pure-Rust FIPS 180-4 SHA-256 verification against GitHub Release `SHA256SUMS.txt`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInstallRequest {
    pub asset_name: String,
    pub asset_url: String,
    pub checksums_url: String,
    pub mirror_prefix: String,
    pub is_portable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInstallResult {
    pub verified_sha256: String,
    pub mode: String,
}

pub fn apply_mirror_url(raw_url: &str, mirror_prefix: &str) -> Result<String, String> {
    let url = raw_url.trim();
    if !url.starts_with("https://") {
        return Err("仅允许使用安全的 https:// 下载地址".to_string());
    }
    let mirror = mirror_prefix.trim();
    if mirror.is_empty() {
        return Ok(url.to_string());
    }
    if !mirror.starts_with("https://") {
        return Err("下载镜像前缀必须以 https:// 开头".to_string());
    }
    let prefix = if mirror.ends_with('/') {
        mirror.to_string()
    } else {
        format!("{mirror}/")
    };
    Ok(format!("{prefix}{url}"))
}

pub fn parse_sha256sums(content: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(name) = parts.next() else {
            continue;
        };
        if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            let clean_name = name.trim_start_matches('*').to_string();
            map.insert(clean_name, hash.to_ascii_lowercase());
        }
    }
    map
}

/// Pure-Rust FIPS 180-4 SHA-256 (zero external crate weight).
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64) * 8;
    let mut padded = Vec::with_capacity(((data.len() + 9 + 63) / 64) * 64);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

#[cfg(windows)]
fn winhttp_download_https(url: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    use std::ffi::c_void;
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetTimeouts, URL_COMPONENTS, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    };

    if !url.starts_with("https://") {
        return Err("仅支持 HTTPS 下载".to_string());
    }

    let url_wide: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    let mut host_buf = vec![0u16; 256];
    let mut path_buf = vec![0u16; 2048];
    let mut extra_buf = vec![0u16; 1024];

    let mut parts = URL_COMPONENTS {
        dwStructSize: std::mem::size_of::<URL_COMPONENTS>() as u32,
        lpszHostName: PWSTR(host_buf.as_mut_ptr()),
        dwHostNameLength: host_buf.len() as u32,
        lpszUrlPath: PWSTR(path_buf.as_mut_ptr()),
        dwUrlPathLength: path_buf.len() as u32,
        lpszExtraInfo: PWSTR(extra_buf.as_mut_ptr()),
        dwExtraInfoLength: extra_buf.len() as u32,
        ..Default::default()
    };

    unsafe {
        WinHttpCrackUrl(&url_wide[..url_wide.len() - 1], 0, &mut parts)
            .map_err(|e| format!("解析下载地址失败: {e}"))?;

        let host_len = parts.dwHostNameLength as usize;
        let path_len = parts.dwUrlPathLength as usize;
        let extra_len = parts.dwExtraInfoLength as usize;
        let host_w: Vec<u16> = host_buf[..host_len]
            .iter()
            .copied()
            .chain(std::iter::once(0))
            .collect();
        let mut full_path_w: Vec<u16> = Vec::with_capacity(path_len + extra_len + 1);
        full_path_w.extend_from_slice(&path_buf[..path_len]);
        full_path_w.extend_from_slice(&extra_buf[..extra_len]);
        if full_path_w.is_empty() {
            full_path_w.push('/' as u16);
        }
        full_path_w.push(0);

        let ua: Vec<u16> = "FlowBar-Updater/0.3\0".encode_utf16().collect();
        let h_session = WinHttpOpen(
            PCWSTR(ua.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if h_session.is_null() {
            return Err("初始化 WinHTTP 会话失败".to_string());
        }

        let _ = WinHttpSetTimeouts(h_session, 10_000, 15_000, 15_000, 60_000);

        let port = if parts.nPort == 0 { 443 } else { parts.nPort };
        let h_connect = WinHttpConnect(h_session, PCWSTR(host_w.as_ptr()), port, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return Err("连接下载服务器失败".to_string());
        }

        let get_w: Vec<u16> = "GET\0".encode_utf16().collect();
        let h_request = WinHttpOpenRequest(
            h_connect,
            PCWSTR(get_w.as_ptr()),
            PCWSTR(full_path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if h_request.is_null() {
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("创建 HTTP 请求失败".to_string());
        }

        let result = (|| -> Result<Vec<u8>, String> {
            WinHttpSendRequest(h_request, None, None, 0, 0, 0)
                .map_err(|e| format!("发送下载请求失败: {e}"))?;
            WinHttpReceiveResponse(h_request, std::ptr::null_mut())
                .map_err(|e| format!("接收服务器响应失败: {e}"))?;

            let mut status_code: u32 = 0;
            let mut status_len = std::mem::size_of::<u32>() as u32;
            WinHttpQueryHeaders(
                h_request,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status_code as *mut u32 as *mut c_void),
                &mut status_len,
                std::ptr::null_mut(),
            )
            .map_err(|e| format!("读取 HTTP 状态码失败: {e}"))?;

            if status_code != 200 {
                return Err(format!("下载失败（HTTP {status_code}）"));
            }

            let mut body = Vec::new();
            loop {
                let mut avail: u32 = 0;
                WinHttpQueryDataAvailable(h_request, &mut avail)
                    .map_err(|e| format!("读取响应长度失败: {e}"))?;
                if avail == 0 {
                    break;
                }
                if body.len().saturating_add(avail as usize) > max_bytes {
                    return Err("下载文件超过安全大小限制".to_string());
                }
                let mut chunk = vec![0u8; (avail as usize).min(65536)];
                let mut read: u32 = 0;
                WinHttpReadData(
                    h_request,
                    chunk.as_mut_ptr() as *mut c_void,
                    chunk.len() as u32,
                    &mut read,
                )
                .map_err(|e| format!("读取下载数据失败: {e}"))?;
                if read == 0 {
                    break;
                }
                body.extend_from_slice(&chunk[..read as usize]);
            }
            Ok(body)
        })();

        let _ = WinHttpCloseHandle(h_request);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);
        result
    }
}

#[cfg(not(windows))]
fn winhttp_download_https(_url: &str, _max_bytes: usize) -> Result<Vec<u8>, String> {
    Err("仅支持 Windows 平台应用内更新".to_string())
}

/// Downloads `SHA256SUMS.txt` and the target release asset, strictly verifies SHA-256,
/// then launches the detached NSIS `/P /UPDATE /R` installer (or a UTF-8 BOM portable swap script).
pub fn download_verify_and_stage_update(
    req: &UpdateInstallRequest,
    daemon_pid: u32,
) -> Result<UpdateInstallResult, String> {
    let asset_name = req.asset_name.trim();
    if asset_name.is_empty()
        || asset_name.contains('/')
        || asset_name.contains('\\')
        || asset_name.contains("..")
    {
        return Err("非法更新包文件名".to_string());
    }

    let sums_url = apply_mirror_url(&req.checksums_url, &req.mirror_prefix)?;
    let asset_url = apply_mirror_url(&req.asset_url, &req.mirror_prefix)?;

    let sums_bytes = winhttp_download_https(&sums_url, 64 * 1024)?;
    let sums_text =
        String::from_utf8(sums_bytes).map_err(|_| "SHA256SUMS.txt 编码格式无效".to_string())?;
    let sums = parse_sha256sums(&sums_text);
    let expected_hash = sums
        .get(asset_name)
        .ok_or_else(|| format!("SHA256SUMS.txt 中未找到 {asset_name} 的校验值，已中止更新"))?;

    let asset_bytes = winhttp_download_https(&asset_url, 32 * 1024 * 1024)?;
    let actual_hash = sha256_hex(&asset_bytes);
    if actual_hash != *expected_hash {
        return Err(format!(
            "安装包 SHA-256 校验失败（期望 {}…，实际 {}…），已拒绝执行",
            &expected_hash[..12],
            &actual_hash[..12]
        ));
    }

    let stage_dir = std::env::temp_dir().join("FlowBar-Update");
    let _ = std::fs::remove_dir_all(&stage_dir);
    std::fs::create_dir_all(&stage_dir).map_err(|e| format!("创建临时更新目录失败: {e}"))?;
    let asset_path = stage_dir.join(asset_name);
    std::fs::write(&asset_path, &asset_bytes).map_err(|e| format!("写入更新文件失败: {e}"))?;

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;

        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let ui_pid = std::process::id();

        if !req.is_portable {
            if !asset_name.to_ascii_lowercase().ends_with(".exe") {
                return Err("安装模式更新包必须为 .exe 安装程序".to_string());
            }
            // /P = passive progress bar (no click-through), /UPDATE = keep config/autostart, /R = auto-relaunch
            Command::new(&asset_path)
                .args(["/P", "/UPDATE", "/R"])
                .current_dir(&stage_dir)
                .creation_flags(CREATE_NEW_PROCESS_GROUP)
                .spawn()
                .map_err(|e| format!("启动安装程序失败: {e}"))?;
            return Ok(UpdateInstallResult {
                verified_sha256: actual_hash,
                mode: "nsis".to_string(),
            });
        } else {
            if !asset_name.to_ascii_lowercase().ends_with(".zip") {
                return Err("便携模式更新包必须为 .zip 压缩包".to_string());
            }
            let current_exe =
                std::env::current_exe().map_err(|e| format!("获取当前程序路径失败: {e}"))?;
            let install_dir = current_exe
                .parent()
                .ok_or_else(|| "无法定位便携版目录".to_string())?;
            let extract_dir = stage_dir.join("extract");
            let script_path = stage_dir.join("apply_portable_update.ps1");
            let log_path = stage_dir.join("update.log");

            let ps_script = format!(
                "$ErrorActionPreference = 'Stop'\n\
                 $zip = '{}'\n\
                 $ext = '{}'\n\
                 $dst = '{}'\n\
                 $exe = '{}'\n\
                 $log = '{}'\n\
                 $pids = @({}, {}) | Where-Object {{ $_ -gt 0 }} | Select-Object -Unique\n\
                 try {{\n\
                   Start-Sleep -Milliseconds 700\n\
                   for ($w = 0; $w -lt 20; $w++) {{\n\
                     $alive = @($pids | Where-Object {{ Get-Process -Id $_ -ErrorAction SilentlyContinue }})\n\
                     if ($alive.Count -eq 0) {{ break }}\n\
                     if ($w -ge 10) {{\n\
                       foreach ($p in $alive) {{ Stop-Process -Id $p -Force -ErrorAction SilentlyContinue }}\n\
                     }}\n\
                     Start-Sleep -Milliseconds 300\n\
                   }}\n\
                   Expand-Archive -Path $zip -DestinationPath $ext -Force\n\
                   $newExe = Join-Path $ext 'flowbar.exe'\n\
                   if (-not (Test-Path $newExe)) {{ throw 'flowbar.exe missing in archive' }}\n\
                   $copied = $false\n\
                   for ($i = 0; $i -lt 40; $i++) {{\n\
                     try {{\n\
                       Copy-Item -LiteralPath $newExe -Destination $exe -Force\n\
                       $copied = $true\n\
                       break\n\
                     }} catch {{\n\
                       Start-Sleep -Milliseconds 300\n\
                     }}\n\
                   }}\n\
                   if (-not $copied) {{ throw 'failed to overwrite target executable' }}\n\
                   foreach ($f in @('README.md', 'LICENSE')) {{\n\
                     $srcF = Join-Path $ext $f\n\
                     if (Test-Path $srcF) {{ Copy-Item -LiteralPath $srcF -Destination (Join-Path $dst $f) -Force -ErrorAction SilentlyContinue }}\n\
                   }}\n\
                   Start-Process -FilePath $exe -WorkingDirectory $dst\n\
                   Start-Sleep -Seconds 2\n\
                   Remove-Item -LiteralPath '{}' -Recurse -Force -ErrorAction SilentlyContinue\n\
                 }} catch {{\n\
                   $_ | Out-String | Set-Content -LiteralPath $log -Encoding UTF8\n\
                   exit 1\n\
                 }}\n",
                asset_path.display().to_string().replace('\'', "''"),
                extract_dir.display().to_string().replace('\'', "''"),
                install_dir.display().to_string().replace('\'', "''"),
                current_exe.display().to_string().replace('\'', "''"),
                log_path.display().to_string().replace('\'', "''"),
                ui_pid,
                daemon_pid,
                stage_dir.display().to_string().replace('\'', "''"),
            );
            // Write UTF-8 WITH BOM so Windows PowerShell 5.1 reads Chinese/Unicode paths properly
            let mut script_bytes = Vec::with_capacity(3 + ps_script.len());
            script_bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            script_bytes.extend_from_slice(ps_script.as_bytes());
            std::fs::write(&script_path, script_bytes)
                .map_err(|e| format!("写入便携版替换脚本失败: {e}"))?;

            Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-WindowStyle",
                    "Hidden",
                    "-File",
                ])
                .arg(&script_path)
                .current_dir(&stage_dir)
                .creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| format!("启动便携版更新脚本失败: {e}"))?;

            return Ok(UpdateInstallResult {
                verified_sha256: actual_hash,
                mode: "portable".to_string(),
            });
        }
    }

    #[cfg(not(windows))]
    {
        let _ = daemon_pid;
        Ok(UpdateInstallResult {
            verified_sha256: actual_hash,
            mode: "noop".to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sha256_standard_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn test_parse_sha256sums_and_mirror() {
        let txt = "a04d69c9557c111589afb5bd7d68d775068e9efbbc60a0a2d6bd2d88c93a97b1  FlowBar_0.2.1_x64-setup.exe\n\
                   ee1f22bac03c835dddec2726e20a1c2ee43e4df1c96f6258e89e44aee543f6aa *FlowBar_0.2.1_x64_portable.zip\n";
        let m = parse_sha256sums(txt);
        assert_eq!(
            m.get("FlowBar_0.2.1_x64-setup.exe").map(String::as_str),
            Some("a04d69c9557c111589afb5bd7d68d775068e9efbbc60a0a2d6bd2d88c93a97b1")
        );
        assert_eq!(
            m.get("FlowBar_0.2.1_x64_portable.zip").map(String::as_str),
            Some("ee1f22bac03c835dddec2726e20a1c2ee43e4df1c96f6258e89e44aee543f6aa")
        );
        assert_eq!(
            apply_mirror_url("https://github.com/Moebyte/FlowBar/releases/download/v0.2.1/a.exe", "https://gh-proxy.com").unwrap(),
            "https://gh-proxy.com/https://github.com/Moebyte/FlowBar/releases/download/v0.2.1/a.exe"
        );
        assert!(apply_mirror_url("http://example.com/a.exe", "").is_err());
    }
}

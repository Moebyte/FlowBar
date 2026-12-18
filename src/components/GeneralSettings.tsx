import React, { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { FolderOpen, Import, RotateCcw, ShieldCheck } from "lucide-react";
import { AppConfig, GeneralConfig, NetworkAdapterInfo, SpeedUnit, UiTheme } from "../types";

interface RuntimeInfo {
  version: string;
  config_path: string;
  is_portable: boolean;
}

interface Props {
  config: AppConfig;
  adapters: NetworkAdapterInfo[];
  onUpdate: (next: AppConfig) => void;
  onReset: () => void;
}

function decodeIniBuffer(buf: ArrayBuffer): string {
  const bytes = new Uint8Array(buf);
  if (bytes.length >= 2 && bytes[0] === 0xff && bytes[1] === 0xfe) {
    return new TextDecoder("utf-16le").decode(bytes.subarray(2));
  }
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return new TextDecoder("gb18030").decode(bytes);
  }
}

export const GeneralSettings: React.FC<Props> = ({
  config,
  adapters,
  onUpdate,
  onReset,
}) => {
  const [runtimeInfo, setRuntimeInfo] = useState<RuntimeInfo | null>(null);
  const [lhmDraft, setLhmDraft] = useState(config.general.lhm_url);
  const [importStatus, setImportStatus] = useState<{ ok: boolean; msg: string } | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    setLhmDraft(config.general.lhm_url);
  }, [config.general.lhm_url]);

  useEffect(() => {
    invoke<RuntimeInfo>("get_runtime_info")
      .then(setRuntimeInfo)
      .catch(() => {});
  }, []);

  const patchGeneral = (partial: Partial<GeneralConfig>) => {
    onUpdate({
      ...config,
      general: { ...config.general, ...partial },
    });
  };

  const handleImportFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;

    try {
      const buf = await file.arrayBuffer();
      const text = decodeIniBuffer(buf);
      const imported = await invoke<AppConfig>("import_traffic_monitor_ini", {
        iniContent: text,
      });
      onUpdate(imported);
      setImportStatus({
        ok: true,
        msg: `已成功导入 ${file.name}（字体 ${imported.taskbar.font_family} ${imported.taskbar.font_size}pt${imported.taskbar.font_bold ? " 粗体" : ""}）`,
      });
    } catch (err) {
      setImportStatus({
        ok: false,
        msg: `导入失败：${String(err)}`,
      });
    }
  };

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h1 className="text-xl font-semibold text-slate-900 dark:text-slate-100">通用与采集设置</h1>
          <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
            配置界面主题、网卡选择、采样频率、开机自启与 TrafficMonitor 配置迁移
          </p>
        </div>
        {runtimeInfo && (
          <span
            className={`rounded-full border px-3 py-1 text-[11px] font-medium ${
              runtimeInfo.is_portable
                ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300"
                : "border-sky-500/35 bg-sky-500/10 text-sky-700 dark:text-sky-300"
            }`}
          >
            v{runtimeInfo.version} · {runtimeInfo.is_portable ? "绿色便携模式" : "标准安装模式"}
          </span>
        )}
      </div>

      {/* Import TrafficMonitor config.ini */}
      <div className="rounded-2xl border border-sky-500/30 bg-sky-50/70 p-4 dark:bg-sky-500/5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <div className="flex items-center gap-2 text-sm font-medium text-slate-900 dark:text-slate-100">
              <Import className="h-4 w-4 text-sky-600 dark:text-sky-400" />
              <span>一键导入原版 TrafficMonitor 配置</span>
            </div>
            <p className="mt-1 text-xs text-slate-600 dark:text-slate-400">
              选择原版目录下的 <code className="text-slate-800 dark:text-slate-200">config.ini</code>，自动迁移任务栏字体、字号、粗体、显示项、布局与纯色/多色风格。
            </p>
          </div>
          <div>
            <input
              ref={fileInputRef}
              type="file"
              accept=".ini"
              onChange={handleImportFile}
              className="hidden"
            />
            <button
              onClick={() => fileInputRef.current?.click()}
              className="rounded-lg bg-sky-600 px-3.5 py-2 text-xs font-medium text-white transition hover:bg-sky-500 dark:bg-sky-500 dark:text-slate-950 dark:hover:bg-sky-400"
            >
              选择 config.ini 导入
            </button>
          </div>
        </div>
        {importStatus && (
          <div
            className={`mt-2.5 text-xs ${
              importStatus.ok
                ? "text-emerald-600 dark:text-emerald-400"
                : "text-rose-600 dark:text-rose-400"
            }`}
          >
            {importStatus.msg}
          </div>
        )}
      </div>

      {/* UI Theme & Network */}
      <div className="space-y-4 rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/70">
        <h2 className="text-sm font-medium text-slate-800 dark:text-slate-200">外观与采样</h2>

        <div className="flex items-center justify-between">
          <div>
            <div className="text-xs font-medium text-slate-800 dark:text-slate-200">控制面板主题</div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400">
              同时同步窗口原生标题栏与界面色彩，默认自动跟随 Windows 系统
            </div>
          </div>
          <div className="flex gap-1.5">
            {(
              [
                ["system", "跟随系统"],
                ["light", "浅色"],
                ["dark", "深色"],
              ] as [UiTheme, string][]
            ).map(([val, lbl]) => (
              <button
                key={val}
                onClick={() => patchGeneral({ ui_theme: val })}
                className={`rounded-lg px-3 py-1 text-xs transition ${
                  config.general.ui_theme === val
                    ? "bg-sky-600 font-medium text-white dark:bg-sky-500 dark:text-slate-950"
                    : "bg-slate-100 text-slate-700 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                }`}
              >
                {lbl}
              </button>
            ))}
          </div>
        </div>

        <div className="flex flex-col gap-1.5 sm:flex-row sm:items-center sm:justify-between">
          <div>
            <div className="text-xs font-medium text-slate-800 dark:text-slate-200">监控网卡</div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400">
              默认自动聚合所有活跃物理网卡，也可手动指定单张物理或虚拟/VPN 网卡
            </div>
          </div>
          <select
            value={config.general.selected_interface ?? ""}
            onChange={(e) =>
              patchGeneral({
                selected_interface: e.target.value === "" ? null : e.target.value,
              })
            }
            className="max-w-[280px] rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-800 outline-none focus:border-sky-500 dark:border-slate-700 dark:bg-slate-950 dark:text-slate-200"
          >
            <option value="">自动 (聚合活跃物理网卡)</option>
            {adapters.map((a) => (
              <option key={a.id} value={a.id}>
                {a.name}
                {a.is_physical ? "" : " (虚拟)"}
                {a.is_up ? "" : " [离线]"}
              </option>
            ))}
          </select>
        </div>

        <div className="flex items-center justify-between">
          <div>
            <div className="text-xs font-medium text-slate-800 dark:text-slate-200">刷新间隔</div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400">
              推荐 1000ms，兼顾实时性与极低 CPU 占用
            </div>
          </div>
          <div className="flex gap-1.5">
            {[500, 1000, 2000].map((ms) => (
              <button
                key={ms}
                onClick={() => patchGeneral({ refresh_interval_ms: ms })}
                className={`rounded-lg px-3 py-1 text-xs transition ${
                  config.general.refresh_interval_ms === ms
                    ? "bg-sky-600 font-medium text-white dark:bg-sky-500 dark:text-slate-950"
                    : "bg-slate-100 text-slate-700 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                }`}
              >
                {ms / 1000}s
              </button>
            ))}
          </div>
        </div>

        <div className="flex items-center justify-between">
          <div>
            <div className="text-xs font-medium text-slate-800 dark:text-slate-200">网速显示单位</div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400">
              字节每秒 (KB/s, MB/s) 或 比特每秒 (Mbps)
            </div>
          </div>
          <div className="flex gap-1.5">
            {(
              [
                ["bytes_per_sec", "B/s (字节)"],
                ["bits_per_sec", "bps (带宽)"],
              ] as [SpeedUnit, string][]
            ).map(([val, lbl]) => (
              <button
                key={val}
                onClick={() => patchGeneral({ speed_unit: val })}
                className={`rounded-lg px-3 py-1 text-xs transition ${
                  config.general.speed_unit === val
                    ? "bg-sky-600 font-medium text-white dark:bg-sky-500 dark:text-slate-950"
                    : "bg-slate-100 text-slate-700 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                }`}
              >
                {lbl}
              </button>
            ))}
          </div>
        </div>
      </div>

      {/* Startup & System */}
      <div className="space-y-4 rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/70">
        <h2 className="text-sm font-medium text-slate-800 dark:text-slate-200">启动与后台行为</h2>

        <label className="flex cursor-pointer items-center justify-between">
          <div>
            <div className="text-xs font-medium text-slate-800 dark:text-slate-200">开机自动启动</div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400">
              写入当前用户注册表启动项 (HKCU)，无需管理员权限
            </div>
          </div>
          <input
            type="checkbox"
            checked={config.general.auto_start}
            onChange={(e) => patchGeneral({ auto_start: e.target.checked })}
            className="h-4 w-4 accent-sky-600 dark:accent-sky-500"
          />
        </label>

        <label className="flex cursor-pointer items-center justify-between">
          <div>
            <div className="text-xs font-medium text-slate-800 dark:text-slate-200">
              启动时静默隐藏主窗口
            </div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400">
              仅在任务栏和系统托盘运行，关闭主窗口后自动释放 WebView2 内存
            </div>
          </div>
          <input
            type="checkbox"
            checked={config.general.start_minimized}
            onChange={(e) => patchGeneral({ start_minimized: e.target.checked })}
            className="h-4 w-4 accent-sky-600 dark:accent-sky-500"
          />
        </label>
      </div>

      {/* Optional External Temperature Source */}
      <div className="space-y-3 rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/70">
        <div className="flex items-center gap-2 text-sm font-medium text-slate-800 dark:text-slate-200">
          <ShieldCheck className="h-4 w-4 text-emerald-600 dark:text-emerald-400" />
          <span>硬件温度扩展（可选）</span>
        </div>
        <p className="text-xs leading-relaxed text-slate-600 dark:text-slate-400">
          FlowBar 默认采用无内核驱动设计（NVIDIA 显卡通过{" "}
          <code className="text-slate-800 dark:text-slate-200">nvml.dll</code>、AMD 显卡通过{" "}
          <code className="text-slate-800 dark:text-slate-200">atiadlxx.dll</code>{" "}
          均可免管理员直读 GPU 温度与占用），避免 WinRing0 驱动触发安全软件误报。如果你本机运行了{" "}
          <span className="font-medium text-slate-800 dark:text-slate-200">
            LibreHardwareMonitor
          </span>{" "}
          并开启了 Remote Web Server，可在下方填入 JSON 接口地址以获取精确 CPU 封装温度：
        </p>
        <div className="flex gap-2">
          <input
            type="text"
            placeholder="例如 http://127.0.0.1:8085/data.json（留空禁用）"
            value={lhmDraft}
            onChange={(e) => setLhmDraft(e.target.value)}
            className="flex-1 rounded-lg border border-slate-300 bg-white px-3 py-1.5 font-mono text-xs text-slate-800 outline-none focus:border-sky-500 dark:border-slate-700 dark:bg-slate-950 dark:text-slate-200"
          />
          <button
            onClick={() => patchGeneral({ lhm_url: lhmDraft.trim() })}
            className="rounded-lg bg-sky-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-sky-500 dark:bg-sky-500 dark:text-slate-950 dark:hover:bg-sky-400"
          >
            应用
          </button>
        </div>
      </div>

      {/* Config file info & reset */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-slate-200/80 bg-white/80 px-4 py-3 text-xs dark:border-slate-800/80 dark:bg-slate-900/50">
        <div className="flex items-center gap-2 text-slate-500 dark:text-slate-400">
          <FolderOpen className="h-4 w-4 text-slate-400 dark:text-slate-500" />
          <span className="font-mono text-[11px]">
            {runtimeInfo?.config_path || "%APPDATA%\\FlowBar\\config.toml"}
          </span>
        </div>
        <button
          onClick={onReset}
          className="inline-flex items-center gap-1.5 rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
        >
          <RotateCcw className="h-3.5 w-3.5" />
          恢复默认配置
        </button>
      </div>
    </div>
  );
};

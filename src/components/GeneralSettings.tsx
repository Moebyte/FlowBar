import React, { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Download, FolderOpen, Import, RotateCcw, ShieldCheck, Upload } from "lucide-react";
import {
  AppConfig,
  AppLanguage,
  GeneralConfig,
  GpuDeviceInfo,
  NetworkAdapterInfo,
  SpeedUnit,
  UiTheme,
} from "../types";
import { LangCode, TEXT } from "../i18n";

interface RuntimeInfo {
  version: string;
  config_path: string;
  is_portable: boolean;
}

interface Props {
  config: AppConfig;
  adapters: NetworkAdapterInfo[];
  gpus: GpuDeviceInfo[];
  lang: LangCode;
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
  gpus,
  lang,
  onUpdate,
  onReset,
}) => {
  const t = TEXT[lang];
  const [runtimeInfo, setRuntimeInfo] = useState<RuntimeInfo | null>(null);
  const [lhmDraft, setLhmDraft] = useState(config.general.lhm_url);
  const [importStatus, setImportStatus] = useState<{ ok: boolean; msg: string } | null>(null);
  const [configMsg, setConfigMsg] = useState<{ ok: boolean; msg: string } | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const tomlInputRef = useRef<HTMLInputElement | null>(null);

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
        msg:
          lang === "zh"
            ? `已成功导入 ${file.name}（字体 ${imported.taskbar.font_family} ${imported.taskbar.font_size}pt${imported.taskbar.font_bold ? " 粗体" : ""}）`
            : `Imported ${file.name} (${imported.taskbar.font_family} ${imported.taskbar.font_size}pt${imported.taskbar.font_bold ? " Bold" : ""})`,
      });
    } catch (err) {
      setImportStatus({
        ok: false,
        msg: lang === "zh" ? `导入失败：${String(err)}` : `Import failed: ${String(err)}`,
      });
    }
  };

  const handleExportToml = async () => {
    try {
      const toml = await invoke<string>("export_config_toml");
      const blob = new Blob([toml], { type: "text/plain;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = "flowbar-config.toml";
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
      URL.revokeObjectURL(url);
      setConfigMsg({
        ok: true,
        msg: lang === "zh" ? "已导出 flowbar-config.toml" : "Exported flowbar-config.toml",
      });
    } catch (err) {
      setConfigMsg({ ok: false, msg: String(err) });
    }
  };

  const handleImportToml = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    try {
      const text = await file.text();
      const imported = await invoke<AppConfig>("import_config_toml", { tomlContent: text });
      onUpdate(imported);
      setConfigMsg({
        ok: true,
        msg: lang === "zh" ? `已恢复配置：${file.name}` : `Restored config from ${file.name}`,
      });
    } catch (err) {
      setConfigMsg({ ok: false, msg: String(err) });
    }
  };

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h1 className="text-xl font-semibold text-slate-900 dark:text-slate-100">
            {t.general.title}
          </h1>
          <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
            {t.general.subtitle}
          </p>
        </div>
        {runtimeInfo && (
          <span
            className={`rounded-full border px-3 py-1 text-[11px] font-medium ${
              runtimeInfo.is_portable
                ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300"
                : "border-[#2563EB]/35 bg-[#2563EB]/10 text-[#2563EB] dark:text-blue-300"
            }`}
          >
            v{runtimeInfo.version} ·{" "}
            {runtimeInfo.is_portable ? t.common.portableMode : t.common.installedMode}
          </span>
        )}
      </div>

      {/* Import TrafficMonitor config.ini */}
      <div className="rounded-2xl border border-[#2563EB]/25 bg-blue-50/70 p-4 dark:bg-blue-500/5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <div className="flex items-center gap-2 text-sm font-medium text-slate-900 dark:text-slate-100">
              <Import className="h-4 w-4 text-[#2563EB] dark:text-blue-400" />
              <span>{t.general.importTitle}</span>
            </div>
            <p className="mt-1 text-xs text-slate-600 dark:text-slate-400">
              {t.general.importDesc}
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
              className="rounded-lg bg-[#2563EB] px-3.5 py-2 text-xs font-medium text-white transition hover:bg-blue-700"
            >
              {t.general.importBtn}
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

      {/* Appearance, Language & Network */}
      <div className="space-y-4 rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/70">
        <h2 className="text-sm font-medium text-slate-800 dark:text-slate-200">
          {t.general.sectionAppearance}
        </h2>

        <div className="flex items-center justify-between">
          <div>
            <div className="text-xs font-medium text-slate-800 dark:text-slate-200">
              {t.general.uiLang}
            </div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400">
              {t.general.uiLangDesc}
            </div>
          </div>
          <div className="flex gap-1.5">
            {(
              [
                ["auto", t.general.langAuto],
                ["zh_cn", "简体中文"],
                ["en_us", "English"],
              ] as [AppLanguage, string][]
            ).map(([val, lbl]) => (
              <button
                key={val}
                onClick={() => patchGeneral({ language: val })}
                className={`rounded-lg px-3 py-1 text-xs transition ${
                  config.general.language === val
                    ? "bg-[#2563EB] font-medium text-white"
                    : "bg-slate-100 text-slate-700 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                }`}
              >
                {lbl}
              </button>
            ))}
          </div>
        </div>

        <div className="flex items-center justify-between">
          <div>
            <div className="text-xs font-medium text-slate-800 dark:text-slate-200">
              {t.general.uiTheme}
            </div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400">
              {t.general.uiThemeDesc}
            </div>
          </div>
          <div className="flex gap-1.5">
            {(
              [
                ["system", t.theme.system],
                ["light", t.theme.lightShort],
                ["dark", t.theme.darkShort],
              ] as [UiTheme, string][]
            ).map(([val, lbl]) => (
              <button
                key={val}
                onClick={() => patchGeneral({ ui_theme: val })}
                className={`rounded-lg px-3 py-1 text-xs transition ${
                  config.general.ui_theme === val
                    ? "bg-[#2563EB] font-medium text-white"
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
            <div className="text-xs font-medium text-slate-800 dark:text-slate-200">
              {t.general.nic}
            </div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400">
              {t.general.nicDesc}
            </div>
          </div>
          <select
            value={config.general.selected_interface ?? ""}
            onChange={(e) =>
              patchGeneral({
                selected_interface: e.target.value === "" ? null : e.target.value,
              })
            }
            className="max-w-[280px] rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-800 outline-none focus:border-[#2563EB] dark:border-slate-700 dark:bg-slate-950 dark:text-slate-200"
          >
            <option value="">{t.general.nicAuto}</option>
            {adapters.map((a) => (
              <option key={a.id} value={a.id}>
                {a.name}
                {a.is_physical ? "" : t.general.virtualTag}
                {a.is_up ? "" : t.general.offlineTag}
              </option>
            ))}
          </select>
        </div>

        <div className="flex flex-col gap-1.5 sm:flex-row sm:items-center sm:justify-between">
          <div>
            <div className="text-xs font-medium text-slate-800 dark:text-slate-200">
              {t.general.gpu}
            </div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400">
              {t.general.gpuDesc}
            </div>
          </div>
          <select
            value={config.general.selected_gpu ?? ""}
            onChange={(e) =>
              patchGeneral({
                selected_gpu: e.target.value === "" ? null : e.target.value,
              })
            }
            className="max-w-[280px] rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-800 outline-none focus:border-[#2563EB] dark:border-slate-700 dark:bg-slate-950 dark:text-slate-200"
          >
            <option value="">{t.general.gpuAuto}</option>
            {gpus.map((g) => (
              <option key={g.id} value={g.id}>
                [{g.vendor}] {g.name}
              </option>
            ))}
          </select>
        </div>

        <div className="flex items-center justify-between">
          <div>
            <div className="text-xs font-medium text-slate-800 dark:text-slate-200">
              {t.general.interval}
            </div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400">
              {t.general.intervalDesc}
            </div>
          </div>
          <div className="flex gap-1.5">
            {[500, 1000, 2000].map((ms) => (
              <button
                key={ms}
                onClick={() => patchGeneral({ refresh_interval_ms: ms })}
                className={`rounded-lg px-3 py-1 text-xs transition ${
                  config.general.refresh_interval_ms === ms
                    ? "bg-[#2563EB] font-medium text-white"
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
            <div className="text-xs font-medium text-slate-800 dark:text-slate-200">
              {t.general.unit}
            </div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400">
              {t.general.unitDesc}
            </div>
          </div>
          <div className="flex gap-1.5">
            {(
              [
                ["bytes_per_sec", t.general.unitByte],
                ["bits_per_sec", t.general.unitBit],
              ] as [SpeedUnit, string][]
            ).map(([val, lbl]) => (
              <button
                key={val}
                onClick={() => patchGeneral({ speed_unit: val })}
                className={`rounded-lg px-3 py-1 text-xs transition ${
                  config.general.speed_unit === val
                    ? "bg-[#2563EB] font-medium text-white"
                    : "bg-slate-100 text-slate-700 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                }`}
              >
                {lbl}
              </button>
            ))}
          </div>
        </div>
      </div>

      {/* Startup & System Behavior */}
      <div className="space-y-4 rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/70">
        <h2 className="text-sm font-medium text-slate-800 dark:text-slate-200">
          {t.general.sectionBehavior}
        </h2>

        <label className="flex cursor-pointer items-center justify-between">
          <div>
            <div className="text-xs font-medium text-slate-800 dark:text-slate-200">
              {t.general.autostart}
            </div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400">
              {t.general.autostartDesc}
            </div>
          </div>
          <input
            type="checkbox"
            checked={config.general.auto_start}
            onChange={(e) => patchGeneral({ auto_start: e.target.checked })}
            className="h-4 w-4 accent-[#2563EB]"
          />
        </label>

        <label className="flex cursor-pointer items-center justify-between">
          <div>
            <div className="text-xs font-medium text-slate-800 dark:text-slate-200">
              {t.general.startMin}
            </div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400">
              {t.general.startMinDesc}
            </div>
          </div>
          <input
            type="checkbox"
            checked={config.general.start_minimized}
            onChange={(e) => patchGeneral({ start_minimized: e.target.checked })}
            className="h-4 w-4 accent-[#2563EB]"
          />
        </label>

        <label className="flex cursor-pointer items-center justify-between">
          <div>
            <div className="text-xs font-medium text-slate-800 dark:text-slate-200">
              {t.general.hideFullscreen}
            </div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400">
              {t.general.hideFullscreenDesc}
            </div>
          </div>
          <input
            type="checkbox"
            checked={config.general.hide_in_fullscreen}
            onChange={(e) => patchGeneral({ hide_in_fullscreen: e.target.checked })}
            className="h-4 w-4 accent-[#2563EB]"
          />
        </label>
      </div>

      {/* Optional External Temperature Source */}
      <div className="space-y-3 rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/70">
        <div className="flex items-center gap-2 text-sm font-medium text-slate-800 dark:text-slate-200">
          <ShieldCheck className="h-4 w-4 text-emerald-600 dark:text-emerald-400" />
          <span>{t.general.tempExtTitle}</span>
        </div>
        <p className="text-xs leading-relaxed text-slate-600 dark:text-slate-400">
          {t.general.tempExtDesc}
        </p>
        <div className="flex gap-2">
          <input
            type="text"
            placeholder={t.general.lhmPlaceholder}
            value={lhmDraft}
            onChange={(e) => setLhmDraft(e.target.value)}
            className="flex-1 rounded-lg border border-slate-300 bg-white px-3 py-1.5 font-mono text-xs text-slate-800 outline-none focus:border-[#2563EB] dark:border-slate-700 dark:bg-slate-950 dark:text-slate-200"
          />
          <button
            onClick={() => patchGeneral({ lhm_url: lhmDraft.trim() })}
            className="rounded-lg bg-[#2563EB] px-3.5 py-1.5 text-xs font-medium text-white hover:bg-blue-700"
          >
            {t.common.apply}
          </button>
        </div>
      </div>

      <div className="space-y-2 rounded-2xl border border-slate-200/80 bg-white/80 px-4 py-3 text-xs dark:border-slate-800/80 dark:bg-slate-900/50">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2 text-slate-500 dark:text-slate-400">
            <FolderOpen className="h-4 w-4 text-slate-400 dark:text-slate-500" />
            <span className="font-mono text-[11px]">
              {runtimeInfo?.config_path || "%APPDATA%\\FlowBar\\config.toml"}
            </span>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <input
              ref={tomlInputRef}
              type="file"
              accept=".toml"
              onChange={handleImportToml}
              className="hidden"
            />
            <button
              onClick={handleExportToml}
              className="inline-flex items-center gap-1.5 rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
            >
              <Download className="h-3.5 w-3.5" />
              {t.general.configExport}
            </button>
            <button
              onClick={() => tomlInputRef.current?.click()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
            >
              <Upload className="h-3.5 w-3.5" />
              {t.general.configImport}
            </button>
            <button
              onClick={onReset}
              className="inline-flex items-center gap-1.5 rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              {t.common.resetDefault}
            </button>
          </div>
        </div>
        {configMsg && (
          <div
            className={`text-[11px] ${
              configMsg.ok
                ? "text-emerald-600 dark:text-emerald-400"
                : "text-rose-600 dark:text-rose-400"
            }`}
          >
            {configMsg.msg}
          </div>
        )}
      </div>
    </div>
  );
};

import React, { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Activity,
  BarChart3,
  Palette,
  Settings,
  Info,
  ArrowUp,
  ArrowDown,
  Sun,
  Moon,
  Monitor,
} from "lucide-react";
import {
  AppConfig,
  GpuDeviceInfo,
  NetworkAdapterInfo,
  SystemMetrics,
  UiTheme,
  formatSpeed,
} from "./types";
import { TEXT, resolveLang } from "./i18n";
import { LiveOverview } from "./components/LiveOverview";
import { TrafficHistory } from "./components/TrafficHistory";
import { StyleSettings } from "./components/StyleSettings";
import { GeneralSettings } from "./components/GeneralSettings";
import { AboutPage } from "./components/AboutPage";
import { FlowBarIcon, FlowBarWordmark } from "./components/BrandLogos";

type TabId = "overview" | "history" | "style" | "general" | "about";
const VALID_TABS: readonly TabId[] = ["overview", "history", "style", "general", "about"];

interface UiAction {
  tab: string;
  auto_check_update: boolean;
}

const EMPTY_METRICS: SystemMetrics = {
  upload_bps: 0,
  download_bps: 0,
  active_adapter_name: "",
  cpu_percent: 0,
  mem_percent: 0,
  mem_used_bytes: 0,
  mem_total_bytes: 0,
  battery_percent: null,
  battery_charging: null,
  disk_read_bps: 0,
  disk_write_bps: 0,
  disk_active_percent: 0,
  gpu_name: "",
  gpu_percent: null,
  gpu_temp_c: null,
  gpu_mem_used_mb: null,
  gpu_mem_total_mb: null,
  cpu_temp_c: null,
  temp_source: "",
  today_upload_bytes: 0,
  today_download_bytes: 0,
};

export function App() {
  const [tab, setTab] = useState<TabId>("overview");
  const [updateCheckSeq, setUpdateCheckSeq] = useState(0);
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [metrics, setMetrics] = useState<SystemMetrics>(EMPTY_METRICS);
  const [adapters, setAdapters] = useState<NetworkAdapterInfo[]>([]);
  const [gpus, setGpus] = useState<GpuDeviceInfo[]>([]);
  const [systemPrefersDark, setSystemPrefersDark] = useState<boolean>(() =>
    window.matchMedia("(prefers-color-scheme: dark)").matches
  );
  const [speedHistory, setSpeedHistory] = useState<{ up: number; down: number }[]>(
    () => Array.from({ length: 45 }, () => ({ up: 0, down: 0 }))
  );

  useEffect(() => {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = (e: MediaQueryListEvent) => setSystemPrefersDark(e.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);

  const uiTheme: UiTheme = config?.general.ui_theme ?? "system";
  const isDark = uiTheme === "dark" || (uiTheme === "system" && systemPrefersDark);
  const lang = resolveLang(config?.general.language);
  const t = TEXT[lang];

  useEffect(() => {
    document.documentElement.classList.toggle("dark", isDark);
  }, [isDark]);

  useEffect(() => {
    invoke<AppConfig>("get_config").then(setConfig).catch(console.error);
    invoke<SystemMetrics>("get_metrics").then(setMetrics).catch(console.error);
    invoke<NetworkAdapterInfo[]>("get_adapters").then(setAdapters).catch(console.error);
    invoke<GpuDeviceInfo[]>("get_gpus").then(setGpus).catch(() => {});

    let unlistenMetrics: (() => void) | undefined;
    let unlistenConfig: (() => void) | undefined;
    let unlistenUiAction: (() => void) | undefined;

    const applyUiAction = (action: UiAction | null | undefined) => {
      if (!action) return;
      if ((VALID_TABS as readonly string[]).includes(action.tab)) {
        setTab(action.tab as TabId);
      }
      if (action.auto_check_update) {
        setUpdateCheckSeq((s) => s + 1);
      }
    };

    listen<SystemMetrics>("metrics-update", (ev) => {
      const m = ev.payload;
      setMetrics(m);
      setSpeedHistory((prev) => [...prev.slice(-44), { up: m.upload_bps, down: m.download_bps }]);
    }).then((fn) => {
      unlistenMetrics = fn;
    });

    listen<AppConfig>("config-updated", (ev) => {
      setConfig(ev.payload);
    }).then((fn) => {
      unlistenConfig = fn;
    });

    listen<UiAction>("ui-action", (ev) => {
      applyUiAction(ev.payload);
    }).then((fn) => {
      unlistenUiAction = fn;
      invoke<UiAction | null>("take_ui_action").then(applyUiAction).catch(() => {});
    });

    const adapterPoll = setInterval(() => {
      invoke<NetworkAdapterInfo[]>("get_adapters").then(setAdapters).catch(() => {});
      invoke<GpuDeviceInfo[]>("get_gpus").then(setGpus).catch(() => {});
    }, 5000);

    return () => {
      unlistenMetrics?.();
      unlistenConfig?.();
      unlistenUiAction?.();
      clearInterval(adapterPoll);
    };
  }, []);

  const handleUpdateConfig = useCallback(async (next: AppConfig) => {
    setConfig(next);
    try {
      const saved = await invoke<AppConfig>("update_config", { newConfig: next });
      setConfig(saved);
    } catch (e) {
      console.error("Failed to save config:", e);
    }
  }, []);

  const handleResetConfig = useCallback(async () => {
    try {
      const def = await invoke<AppConfig>("reset_config");
      setConfig(def);
    } catch (e) {
      console.error("Failed to reset config:", e);
    }
  }, []);

  const setTheme = (nextTheme: UiTheme) => {
    if (!config) return;
    handleUpdateConfig({
      ...config,
      general: { ...config.general, ui_theme: nextTheme },
    });
  };

  const navItems: { id: TabId; label: string; icon: React.ReactNode }[] = [
    { id: "overview", label: t.nav.overview, icon: <Activity className="h-4 w-4" /> },
    { id: "history", label: t.nav.history, icon: <BarChart3 className="h-4 w-4" /> },
    { id: "style", label: t.nav.style, icon: <Palette className="h-4 w-4" /> },
    { id: "general", label: t.nav.general, icon: <Settings className="h-4 w-4" /> },
    { id: "about", label: t.nav.about, icon: <Info className="h-4 w-4" /> },
  ];

  const themeOptions: { id: UiTheme; label: string; icon: React.ReactNode }[] = [
    { id: "system", label: t.theme.system, icon: <Monitor className="h-3.5 w-3.5" /> },
    { id: "light", label: t.theme.light, icon: <Sun className="h-3.5 w-3.5" /> },
    { id: "dark", label: t.theme.dark, icon: <Moon className="h-3.5 w-3.5" /> },
  ];

  const unit = config?.general.speed_unit ?? "bytes_per_sec";

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[#F4F7FC] text-slate-900 transition-colors duration-150 dark:bg-slate-950 dark:text-slate-100">
      <aside className="flex w-56 shrink-0 flex-col justify-between border-r border-slate-200/90 bg-white/95 p-4 dark:border-slate-800/80 dark:bg-slate-900/70">
        <div>
          <div className="mb-6 flex items-center gap-2.5 px-1.5">
            <FlowBarIcon className="h-9 w-9 shrink-0 drop-shadow-2xs" />
            <div>
              <FlowBarWordmark className="text-[17px] leading-tight" />
              <div className="text-[10px] font-medium text-slate-400 dark:text-slate-500">
                by Moebyte
              </div>
            </div>
          </div>

          <nav className="space-y-1">
            {navItems.map((item) => {
              const active = tab === item.id;
              return (
                <button
                  key={item.id}
                  onClick={() => setTab(item.id)}
                  className={`flex w-full items-center gap-2.5 rounded-xl px-3 py-2.5 text-left text-xs font-medium transition ${
                    active
                      ? "bg-[#2563EB]/10 text-[#2563EB] ring-1 ring-[#2563EB]/20 dark:bg-blue-500/15 dark:text-blue-300 dark:ring-blue-500/30"
                      : "text-slate-600 hover:bg-slate-100 hover:text-slate-900 dark:text-slate-400 dark:hover:bg-slate-800/60 dark:hover:text-slate-200"
                  }`}
                >
                  {item.icon}
                  <span>{item.label}</span>
                </button>
              );
            })}
          </nav>
        </div>

        <div className="space-y-2.5">
          <div className="grid grid-cols-3 gap-1 rounded-xl border border-slate-200/90 bg-slate-100/80 p-1 dark:border-slate-800 dark:bg-slate-950/70">
            {themeOptions.map((opt) => {
              const active = uiTheme === opt.id;
              return (
                <button
                  key={opt.id}
                  onClick={() => setTheme(opt.id)}
                  title={opt.label}
                  className={`flex items-center justify-center rounded-lg py-1.5 transition ${
                    active
                      ? "bg-white text-[#2563EB] shadow-xs dark:bg-slate-800 dark:text-blue-400"
                      : "text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200"
                  }`}
                >
                  {opt.icon}
                </button>
              );
            })}
          </div>

          <div className="rounded-xl border border-slate-200/90 bg-slate-50/90 p-3 font-mono text-[11px] dark:border-slate-800 dark:bg-slate-950/70">
            <div className="flex items-center justify-between text-[#2563EB] dark:text-blue-400">
              <span className="inline-flex items-center gap-1">
                <ArrowUp className="h-3 w-3" /> {t.common.upload}
              </span>
              <span>{formatSpeed(metrics.upload_bps, unit)}</span>
            </div>
            <div className="mt-1.5 flex items-center justify-between text-cyan-600 dark:text-cyan-300">
              <span className="inline-flex items-center gap-1">
                <ArrowDown className="h-3 w-3" /> {t.common.download}
              </span>
              <span>{formatSpeed(metrics.download_bps, unit)}</span>
            </div>
          </div>
        </div>
      </aside>

      <main className="flex-1 overflow-y-auto p-6">
        <div className="mx-auto max-w-4xl">
          {tab === "overview" && (
            <LiveOverview
              metrics={metrics}
              unit={unit}
              speedHistory={speedHistory}
              lang={lang}
            />
          )}
          {tab === "history" && <TrafficHistory lang={lang} />}
          {tab === "style" && config && (
            <StyleSettings
              config={config}
              metrics={metrics}
              isDark={isDark}
              lang={lang}
              onUpdate={handleUpdateConfig}
            />
          )}
          {tab === "general" && config && (
            <GeneralSettings
              config={config}
              adapters={adapters}
              gpus={gpus}
              lang={lang}
              onUpdate={handleUpdateConfig}
              onReset={handleResetConfig}
            />
          )}
          {tab === "about" && config && (
            <AboutPage
              config={config}
              lang={lang}
              onUpdate={handleUpdateConfig}
              autoCheckSeq={updateCheckSeq}
            />
          )}
        </div>
      </main>
    </div>
  );
}

export default App;

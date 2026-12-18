import React, { useEffect, useState } from "react";
import { AlertTriangle, ArrowDown, ArrowUp } from "lucide-react";
import {
  AppConfig,
  MetricItemKind,
  SystemMetrics,
  TaskbarConfig,
  TaskbarMonitorMode,
  formatSpeed,
} from "../types";
import { LangCode, TEXT } from "../i18n";

interface Props {
  config: AppConfig;
  metrics: SystemMetrics;
  isDark: boolean;
  lang: LangCode;
  onUpdate: (next: AppConfig) => void;
}

const FONT_PRESETS = [
  { value: "Microsoft YaHei", label: "微软雅黑 (Microsoft YaHei)" },
  { value: "Microsoft YaHei UI", label: "Microsoft YaHei UI" },
  { value: "Segoe UI", label: "Segoe UI" },
  { value: "Consolas", label: "Consolas" },
  { value: "Cascadia Mono", label: "Cascadia Mono" },
  { value: "Arial", label: "Arial" },
];

export const StyleSettings: React.FC<Props> = ({ config, metrics, isDark, lang, onUpdate }) => {
  const t = TEXT[lang];
  const tb = config.taskbar;
  const [previewDarkBar, setPreviewDarkBar] = useState(isDark);

  useEffect(() => {
    setPreviewDarkBar(isDark);
  }, [isDark]);

  const patchTaskbar = (partial: Partial<TaskbarConfig>) => {
    onUpdate({
      ...config,
      taskbar: { ...tb, ...partial },
    });
  };

  const itemMeta: Record<
    MetricItemKind,
    { key: keyof TaskbarConfig; label: string; colorKey: keyof TaskbarConfig }
  > = {
    net: { key: "show_net", label: t.style.itemNet, colorKey: "color_down" },
    cpu: { key: "show_cpu", label: t.style.itemCpu, colorKey: "color_cpu" },
    mem: { key: "show_mem", label: t.style.itemMem, colorKey: "color_mem" },
    gpu: { key: "show_gpu", label: t.style.itemGpu, colorKey: "color_gpu" },
    disk: { key: "show_disk", label: t.style.itemDisk, colorKey: "color_disk" },
    temp: { key: "show_temp", label: t.style.itemTemp, colorKey: "color_temp" },
  };

  const defaultOrder: MetricItemKind[] = ["net", "cpu", "mem", "gpu", "disk", "temp"];
  const itemOrder: MetricItemKind[] =
    tb.item_order && tb.item_order.length === 6 ? tb.item_order : defaultOrder;

  const moveItem = (idx: number, delta: -1 | 1) => {
    const nextIdx = idx + delta;
    if (nextIdx < 0 || nextIdx >= itemOrder.length) return;
    const copy = [...itemOrder];
    const [picked] = copy.splice(idx, 1);
    copy.splice(nextIdx, 0, picked);
    patchTaskbar({ item_order: copy });
  };

  const colorPickers: { key: keyof TaskbarConfig; label: string }[] = [
    { key: "color_up", label: t.style.cUp },
    { key: "color_down", label: t.style.cDown },
    { key: "color_cpu", label: t.style.cCpu },
    { key: "color_mem", label: t.style.cMem },
    { key: "color_gpu", label: t.style.cGpu },
    { key: "color_disk", label: t.style.cDisk },
    { key: "color_temp", label: t.style.cTemp },
    { key: "color_label", label: t.style.cLabel },
  ];

  const cn = tb.label_style === "chinese";
  const uniformText = previewDarkBar ? "#FFFFFF" : "#000000";
  const previewLabelColor = tb.uniform_color
    ? uniformText
    : !previewDarkBar && tb.follow_system_theme
      ? "#0F172A"
      : tb.color_label;

  const previewCells: { label: string; val: string; color: string }[] = [];
  for (const kind of itemOrder) {
    if (kind === "net" && tb.show_net) {
      previewCells.push({
        label: cn ? "上传:" : "↑",
        val: formatSpeed(metrics.upload_bps, config.general.speed_unit),
        color: tb.uniform_color ? uniformText : tb.color_up,
      });
      previewCells.push({
        label: cn ? "下载:" : "↓",
        val: formatSpeed(metrics.download_bps, config.general.speed_unit),
        color: tb.uniform_color ? uniformText : tb.color_down,
      });
    } else if (kind === "cpu" && tb.show_cpu) {
      const hot = tb.enable_alerts && metrics.cpu_percent >= tb.alert_cpu_percent;
      previewCells.push({
        label: cn ? "CPU:" : "CPU",
        val: `${metrics.cpu_percent.toFixed(0)}%`,
        color: hot ? tb.color_alert : tb.uniform_color ? uniformText : tb.color_cpu,
      });
    } else if (kind === "mem" && tb.show_mem) {
      const hot = tb.enable_alerts && metrics.mem_percent >= tb.alert_mem_percent;
      previewCells.push({
        label: cn ? "内存:" : "MEM",
        val: `${metrics.mem_percent.toFixed(0)}%`,
        color: hot ? tb.color_alert : tb.uniform_color ? uniformText : tb.color_mem,
      });
    } else if (kind === "gpu" && tb.show_gpu) {
      previewCells.push({
        label: cn ? "显卡:" : "GPU",
        val: metrics.gpu_percent !== null ? `${metrics.gpu_percent.toFixed(0)}%` : "--%",
        color: tb.uniform_color ? uniformText : tb.color_gpu,
      });
    } else if (kind === "disk" && tb.show_disk) {
      previewCells.push({
        label: cn ? "硬盘:" : "DSK",
        val: formatSpeed(metrics.disk_read_bps + metrics.disk_write_bps, "bytes_per_sec"),
        color: tb.uniform_color ? uniformText : tb.color_disk,
      });
    } else if (kind === "temp" && tb.show_temp) {
      const tempVal = metrics.cpu_temp_c ?? metrics.gpu_temp_c;
      const hot = tb.enable_alerts && tempVal !== null && tempVal >= tb.alert_temp_c;
      previewCells.push({
        label: cn ? "温度:" : "TMP",
        val: tempVal !== null ? `${tempVal.toFixed(0)}°C` : "--°C",
        color: hot ? tb.color_alert : tb.uniform_color ? uniformText : tb.color_temp,
      });
    }
  }

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-xl font-semibold text-slate-900 dark:text-slate-100">
          {t.style.title}
        </h1>
        <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">{t.style.subtitle}</p>
      </div>

      {/* Live Preview Strip */}
      <div className="rounded-2xl border border-slate-200/80 bg-white p-4 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/70">
        <div className="mb-2 flex items-center justify-between text-xs text-slate-500 dark:text-slate-400">
          <span>{t.style.previewTitle}</span>
          <div className="flex items-center gap-2">
            <button
              onClick={() => setPreviewDarkBar(false)}
              className={`rounded px-2 py-0.5 text-[11px] transition ${
                !previewDarkBar
                  ? "bg-[#2563EB] text-white"
                  : "bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-400"
              }`}
            >
              {t.style.previewLight}
            </button>
            <button
              onClick={() => setPreviewDarkBar(true)}
              className={`rounded px-2 py-0.5 text-[11px] transition ${
                previewDarkBar
                  ? "bg-[#2563EB] text-white"
                  : "bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-400"
              }`}
            >
              {t.style.previewDark}
            </button>
          </div>
        </div>
        <div
          className={`flex h-12 items-center justify-center rounded-xl border px-4 transition-colors ${
            previewDarkBar
              ? "border-slate-800 bg-[#1f2124]"
              : "border-slate-300/90 bg-[#e9eef6]"
          }`}
        >
          <div
            className="inline-flex items-center rounded-md px-2.5 py-1"
            style={{
              fontFamily: tb.font_family,
              fontSize: `${Math.max(10, tb.font_size + 2)}px`,
              fontWeight: tb.font_bold ? 700 : 400,
              gap: `${tb.item_spacing}px`,
              backgroundColor:
                tb.bg_opacity === 0
                  ? "transparent"
                  : `${tb.bg_color}${tb.bg_opacity.toString(16).padStart(2, "0")}`,
            }}
          >
            {tb.layout === "two_row"
              ? Array.from({ length: Math.ceil(previewCells.length / 2) }).map((_, colIdx) => {
                  const top = previewCells[colIdx * 2];
                  const bot = previewCells[colIdx * 2 + 1];
                  return (
                    <div key={colIdx} className="flex flex-col leading-tight">
                      {top && (
                        <div className="flex items-center justify-between gap-1.5">
                          <span
                            style={{
                              color:
                                top.label === "↑" && !tb.uniform_color
                                  ? top.color
                                  : previewLabelColor,
                            }}
                          >
                            {top.label}
                          </span>
                          <span className="font-mono" style={{ color: top.color }}>
                            {top.val}
                          </span>
                        </div>
                      )}
                      {bot && (
                        <div className="flex items-center justify-between gap-1.5">
                          <span
                            style={{
                              color:
                                bot.label === "↓" && !tb.uniform_color
                                  ? bot.color
                                  : previewLabelColor,
                            }}
                          >
                            {bot.label}
                          </span>
                          <span className="font-mono" style={{ color: bot.color }}>
                            {bot.val}
                          </span>
                        </div>
                      )}
                    </div>
                  );
                })
              : previewCells.map((c, idx) => (
                  <div key={idx} className="flex items-center gap-1">
                    <span
                      style={{
                        color:
                          (c.label === "↑" || c.label === "↓") && !tb.uniform_color
                            ? c.color
                            : previewLabelColor,
                      }}
                    >
                      {c.label}
                    </span>
                    <span className="font-mono" style={{ color: c.color }}>
                      {c.val}
                    </span>
                  </div>
                ))}
          </div>
        </div>
      </div>

      {/* Master Controls & Display Items */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <div className="space-y-4 rounded-2xl border border-slate-200/80 bg-white p-4 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/70">
          <h2 className="text-sm font-medium text-slate-800 dark:text-slate-200">
            {t.style.basicSection}
          </h2>

          <label className="flex cursor-pointer items-center justify-between">
            <span className="text-xs text-slate-700 dark:text-slate-300">
              {t.style.enableTaskbar}
            </span>
            <input
              type="checkbox"
              checked={tb.enabled}
              onChange={(e) => patchTaskbar({ enabled: e.target.checked })}
              className="h-4 w-4 accent-[#2563EB]"
            />
          </label>

          <label className="flex cursor-pointer items-center justify-between">
            <span className="text-xs text-slate-700 dark:text-slate-300">
              {t.style.enableTooltip}
            </span>
            <input
              type="checkbox"
              checked={tb.show_tooltip}
              onChange={(e) => patchTaskbar({ show_tooltip: e.target.checked })}
              className="h-4 w-4 accent-[#2563EB]"
            />
          </label>

          <label className="flex cursor-pointer items-center justify-between">
            <span className="text-xs text-slate-700 dark:text-slate-300">
              {t.style.smartAvoid}
            </span>
            <input
              type="checkbox"
              checked={tb.smart_avoid ?? true}
              onChange={(e) => patchTaskbar({ smart_avoid: e.target.checked })}
              className="h-4 w-4 accent-[#2563EB]"
            />
          </label>

          <div className="flex items-center justify-between">
            <span className="text-xs text-slate-700 dark:text-slate-300">
              {t.style.monitorMode}
            </span>
            <div className="flex gap-1.5">
              {(
                [
                  ["primary", t.style.monPrimary],
                  ["secondary", t.style.monSecondary],
                  ["all", t.style.monAll],
                ] as [TaskbarMonitorMode, string][]
              ).map(([val, lbl]) => (
                <button
                  key={val}
                  onClick={() => patchTaskbar({ monitor_mode: val })}
                  className={`rounded-lg px-2.5 py-1 text-xs transition ${
                    (tb.monitor_mode ?? "primary") === val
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
            <span className="text-xs text-slate-700 dark:text-slate-300">{t.style.layout}</span>
            <div className="flex gap-1.5">
              {(
                [
                  ["two_row", t.style.twoRow],
                  ["single_row", t.style.singleRow],
                ] as const
              ).map(([val, lbl]) => (
                <button
                  key={val}
                  onClick={() => patchTaskbar({ layout: val })}
                  className={`rounded-lg px-2.5 py-1 text-xs transition ${
                    tb.layout === val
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
            <span className="text-xs text-slate-700 dark:text-slate-300">
              {t.style.labelStyle}
            </span>
            <div className="flex gap-1.5">
              <button
                onClick={() => patchTaskbar({ label_style: "chinese" })}
                className={`rounded-lg px-2.5 py-1 text-xs transition ${
                  tb.label_style === "chinese"
                    ? "bg-[#2563EB] font-medium text-white"
                    : "bg-slate-100 text-slate-700 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                }`}
              >
                {t.style.labelCn}
              </button>
              <button
                onClick={() => patchTaskbar({ label_style: "compact" })}
                className={`rounded-lg px-2.5 py-1 text-xs transition ${
                  tb.label_style === "compact"
                    ? "bg-[#2563EB] font-medium text-white"
                    : "bg-slate-100 text-slate-700 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                }`}
              >
                {t.style.labelCompact}
              </button>
            </div>
          </div>

          <div className="flex items-center justify-between">
            <span className="text-xs text-slate-700 dark:text-slate-300">
              {t.style.dockAnchor}
            </span>
            <div className="flex gap-1.5">
              <button
                onClick={() => patchTaskbar({ align_right: true })}
                className={`rounded-lg px-2.5 py-1 text-xs transition ${
                  tb.align_right
                    ? "bg-[#2563EB] font-medium text-white"
                    : "bg-slate-100 text-slate-700 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                }`}
              >
                {t.style.dockRight}
              </button>
              <button
                onClick={() => patchTaskbar({ align_right: false })}
                className={`rounded-lg px-2.5 py-1 text-xs transition ${
                  !tb.align_right
                    ? "bg-[#2563EB] font-medium text-white"
                    : "bg-slate-100 text-slate-700 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                }`}
              >
                {t.style.dockLeft}
              </button>
            </div>
          </div>

          <div className="pt-1">
            <div className="mb-2 text-xs text-slate-500 dark:text-slate-400">
              {t.style.itemsHint}
            </div>
            <div className="space-y-1.5">
              {itemOrder.map((kind, idx) => {
                const item = itemMeta[kind];
                const active = Boolean(tb[item.key]);
                return (
                  <div
                    key={kind}
                    className={`flex items-center justify-between rounded-xl border px-3 py-1.5 text-xs transition ${
                      active
                        ? "border-[#2563EB]/45 bg-[#2563EB]/8 text-slate-900 dark:bg-blue-500/12 dark:text-slate-100"
                        : "border-slate-200 bg-slate-50/70 text-slate-500 dark:border-slate-800 dark:bg-slate-950/40 dark:text-slate-400"
                    }`}
                  >
                    <button
                      onClick={() =>
                        patchTaskbar({ [item.key]: !active } as Partial<TaskbarConfig>)
                      }
                      className="flex flex-1 items-center gap-2 text-left"
                    >
                      <span
                        className="h-2.5 w-2.5 shrink-0 rounded-full"
                        style={{
                          backgroundColor: active ? String(tb[item.colorKey]) : "#94A3B8",
                        }}
                      />
                      <span>{item.label}</span>
                    </button>
                    <div className="flex items-center gap-1">
                      <button
                        onClick={() => moveItem(idx, -1)}
                        disabled={idx === 0}
                        title="Up"
                        className="rounded p-1 text-slate-500 hover:bg-slate-200/70 disabled:opacity-30 dark:text-slate-400 dark:hover:bg-slate-800"
                      >
                        <ArrowUp className="h-3.5 w-3.5" />
                      </button>
                      <button
                        onClick={() => moveItem(idx, 1)}
                        disabled={idx === itemOrder.length - 1}
                        title="Down"
                        className="rounded p-1 text-slate-500 hover:bg-slate-200/70 disabled:opacity-30 dark:text-slate-400 dark:hover:bg-slate-800"
                      >
                        <ArrowDown className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        </div>

        {/* Font & Position Sliders */}
        <div className="space-y-3.5 rounded-2xl border border-slate-200/80 bg-white p-4 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/70">
          <h2 className="text-sm font-medium text-slate-800 dark:text-slate-200">
            {t.style.fontPosSection}
          </h2>

          <div className="flex items-center justify-between gap-3">
            <span className="text-xs text-slate-700 dark:text-slate-300">{t.style.font}</span>
            <div className="flex items-center gap-2">
              <select
                value={tb.font_family}
                onChange={(e) => patchTaskbar({ font_family: e.target.value })}
                className="rounded-lg border border-slate-300 bg-white px-2.5 py-1 text-xs text-slate-800 outline-none focus:border-[#2563EB] dark:border-slate-700 dark:bg-slate-950 dark:text-slate-200"
              >
                {!FONT_PRESETS.some((f) => f.value === tb.font_family) && (
                  <option value={tb.font_family}>{tb.font_family}</option>
                )}
                {FONT_PRESETS.map((f) => (
                  <option key={f.value} value={f.value}>
                    {f.label}
                  </option>
                ))}
              </select>
              <label className="inline-flex cursor-pointer items-center gap-1.5 text-xs text-slate-700 dark:text-slate-300">
                <input
                  type="checkbox"
                  checked={tb.font_bold}
                  onChange={(e) => patchTaskbar({ font_bold: e.target.checked })}
                  className="accent-[#2563EB]"
                />
                {t.style.bold}
              </label>
            </div>
          </div>

          <SliderRow
            label={t.style.fontSize}
            value={tb.font_size}
            min={7}
            max={16}
            unit="pt"
            onChange={(v) => patchTaskbar({ font_size: v })}
          />
          <SliderRow
            label={t.style.offsetX}
            value={tb.horizontal_offset}
            min={-600}
            max={600}
            unit="px"
            onChange={(v) => patchTaskbar({ horizontal_offset: v })}
          />
          <SliderRow
            label={t.style.offsetY}
            value={tb.vertical_offset}
            min={-12}
            max={12}
            unit="px"
            onChange={(v) => patchTaskbar({ vertical_offset: v })}
          />
          <SliderRow
            label={t.style.spacing}
            value={tb.item_spacing}
            min={4}
            max={28}
            unit="px"
            onChange={(v) => patchTaskbar({ item_spacing: v })}
          />
          <SliderRow
            label={t.style.bgOpacity}
            value={tb.bg_opacity}
            min={0}
            max={240}
            unit=""
            onChange={(v) => patchTaskbar({ bg_opacity: v })}
          />
        </div>
      </div>

      {/* High-Load Restrained Color Alerts */}
      <div className="rounded-2xl border border-slate-200/80 bg-white p-4 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/70">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
          <div>
            <div className="flex items-center gap-2 text-sm font-medium text-slate-800 dark:text-slate-200">
              <AlertTriangle className="h-4 w-4 text-rose-500" />
              <span>{t.style.alertSection}</span>
            </div>
            <p className="mt-0.5 text-[11px] text-slate-500 dark:text-slate-400">
              {t.style.alertDesc}
            </p>
          </div>
          <label className="inline-flex cursor-pointer items-center gap-2 text-xs text-slate-700 dark:text-slate-300">
            <input
              type="checkbox"
              checked={tb.enable_alerts}
              onChange={(e) => patchTaskbar({ enable_alerts: e.target.checked })}
              className="accent-[#2563EB]"
            />
            {t.style.enableAlerts}
          </label>
        </div>

        <div
          className={`grid grid-cols-1 gap-4 sm:grid-cols-4 ${tb.enable_alerts ? "" : "pointer-events-none opacity-45"}`}
        >
          <SliderRow
            label={t.style.alertCpu}
            value={tb.alert_cpu_percent}
            min={50}
            max={100}
            unit="%"
            onChange={(v) => patchTaskbar({ alert_cpu_percent: v })}
          />
          <SliderRow
            label={t.style.alertMem}
            value={tb.alert_mem_percent}
            min={50}
            max={100}
            unit="%"
            onChange={(v) => patchTaskbar({ alert_mem_percent: v })}
          />
          <SliderRow
            label={t.style.alertTemp}
            value={tb.alert_temp_c}
            min={45}
            max={110}
            unit="°C"
            onChange={(v) => patchTaskbar({ alert_temp_c: v })}
          />
          <label className="flex items-center justify-between rounded-xl border border-slate-200 bg-slate-50/70 px-3 py-2 text-xs text-slate-700 dark:border-slate-800 dark:bg-slate-950/50 dark:text-slate-300">
            <span>{t.style.alertColor}</span>
            <input
              type="color"
              value={tb.color_alert}
              onChange={(e) => patchTaskbar({ color_alert: e.target.value.toUpperCase() })}
              className="h-6 w-8 cursor-pointer rounded border-0 bg-transparent"
            />
          </label>
        </div>
      </div>

      {/* Colors */}
      <div className="rounded-2xl border border-slate-200/80 bg-white p-4 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/70">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
          <h2 className="text-sm font-medium text-slate-800 dark:text-slate-200">
            {t.style.colorSection}
          </h2>
          <div className="flex items-center gap-4">
            <label className="inline-flex cursor-pointer items-center gap-2 text-xs text-slate-700 dark:text-slate-300">
              <input
                type="checkbox"
                checked={tb.uniform_color}
                onChange={(e) => patchTaskbar({ uniform_color: e.target.checked })}
                className="accent-[#2563EB]"
              />
              {t.style.uniformColor}
            </label>
            <label className="inline-flex cursor-pointer items-center gap-2 text-xs text-slate-700 dark:text-slate-300">
              <input
                type="checkbox"
                checked={tb.follow_system_theme}
                onChange={(e) => patchTaskbar({ follow_system_theme: e.target.checked })}
                className="accent-[#2563EB]"
              />
              {t.style.followTheme}
            </label>
          </div>
        </div>
        <div
          className={`grid grid-cols-2 gap-3 sm:grid-cols-4 ${tb.uniform_color ? "opacity-45" : ""}`}
        >
          {colorPickers.map((cp) => (
            <label
              key={cp.key}
              className="flex items-center justify-between rounded-xl border border-slate-200 bg-slate-50/70 px-3 py-2 text-xs text-slate-700 dark:border-slate-800 dark:bg-slate-950/50 dark:text-slate-300"
            >
              <span>{cp.label}</span>
              <input
                type="color"
                value={String(tb[cp.key])}
                onChange={(e) =>
                  patchTaskbar({ [cp.key]: e.target.value.toUpperCase() } as Partial<TaskbarConfig>)
                }
                className="h-6 w-8 cursor-pointer rounded border-0 bg-transparent"
              />
            </label>
          ))}
        </div>
      </div>
    </div>
  );
};

const SliderRow: React.FC<{
  label: string;
  value: number;
  min: number;
  max: number;
  unit: string;
  onChange: (val: number) => void;
}> = ({ label, value, min, max, unit, onChange }) => (
  <div>
    <div className="mb-1 flex items-center justify-between text-xs">
      <span className="text-slate-700 dark:text-slate-300">{label}</span>
      <span className="font-mono text-[#2563EB] dark:text-blue-400">
        {value}
        {unit}
      </span>
    </div>
    <input
      type="range"
      min={min}
      max={max}
      value={value}
      onChange={(e) => onChange(Number(e.target.value))}
      className="w-full accent-[#2563EB]"
    />
  </div>
);

import React, { useEffect, useState } from "react";
import { AppConfig, SystemMetrics, TaskbarConfig, formatSpeed } from "../types";

interface Props {
  config: AppConfig;
  metrics: SystemMetrics;
  isDark: boolean;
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

export const StyleSettings: React.FC<Props> = ({ config, metrics, isDark, onUpdate }) => {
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

  const toggleItems: { key: keyof TaskbarConfig; label: string; colorKey: keyof TaskbarConfig }[] = [
    { key: "show_net", label: "网络速率 (↑↓)", colorKey: "color_down" },
    { key: "show_cpu", label: "CPU 使用率", colorKey: "color_cpu" },
    { key: "show_mem", label: "内存使用率", colorKey: "color_mem" },
    { key: "show_gpu", label: "GPU 使用率", colorKey: "color_gpu" },
    { key: "show_disk", label: "磁盘吞吐", colorKey: "color_disk" },
    { key: "show_temp", label: "硬件温度", colorKey: "color_temp" },
  ];

  const colorPickers: { key: keyof TaskbarConfig; label: string }[] = [
    { key: "color_up", label: "上传颜色" },
    { key: "color_down", label: "下载颜色" },
    { key: "color_cpu", label: "CPU 颜色" },
    { key: "color_mem", label: "内存颜色" },
    { key: "color_gpu", label: "GPU 颜色" },
    { key: "color_disk", label: "磁盘颜色" },
    { key: "color_temp", label: "温度颜色" },
    { key: "color_label", label: "标签文字" },
  ];

  const cn = tb.label_style === "chinese";
  const uniformText = previewDarkBar ? "#FFFFFF" : "#000000";
  const previewLabelColor = tb.uniform_color
    ? uniformText
    : !previewDarkBar && tb.follow_system_theme
      ? "#0F172A"
      : tb.color_label;

  const previewCells: { label: string; val: string; color: string }[] = [];
  if (tb.show_net) {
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
  }
  if (tb.show_cpu) {
    previewCells.push({
      label: cn ? "CPU:" : "CPU",
      val: `${metrics.cpu_percent.toFixed(0)}%`,
      color: tb.uniform_color ? uniformText : tb.color_cpu,
    });
  }
  if (tb.show_mem) {
    previewCells.push({
      label: cn ? "内存:" : "MEM",
      val: `${metrics.mem_percent.toFixed(0)}%`,
      color: tb.uniform_color ? uniformText : tb.color_mem,
    });
  }
  if (tb.show_gpu) {
    previewCells.push({
      label: cn ? "显卡:" : "GPU",
      val: metrics.gpu_percent !== null ? `${metrics.gpu_percent.toFixed(0)}%` : "--%",
      color: tb.uniform_color ? uniformText : tb.color_gpu,
    });
  }
  if (tb.show_disk) {
    previewCells.push({
      label: cn ? "硬盘:" : "DSK",
      val: formatSpeed(metrics.disk_read_bps + metrics.disk_write_bps, "bytes_per_sec"),
      color: tb.uniform_color ? uniformText : tb.color_disk,
    });
  }
  if (tb.show_temp) {
    const t = metrics.cpu_temp_c ?? metrics.gpu_temp_c;
    previewCells.push({
      label: cn ? "温度:" : "TMP",
      val: t !== null ? `${t.toFixed(0)}°C` : "--°C",
      color: tb.uniform_color ? uniformText : tb.color_temp,
    });
  }

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-xl font-semibold text-slate-900 dark:text-slate-100">任务栏外观与位置</h1>
        <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
          所有修改都会实时热更新到 Windows 任务栏并自动保存至配置文件
        </p>
      </div>

      {/* Live Preview Strip */}
      <div className="rounded-2xl border border-slate-200/80 bg-white p-4 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/70">
        <div className="mb-2 flex items-center justify-between text-xs text-slate-500 dark:text-slate-400">
          <span>实时任务栏样式预览</span>
          <div className="flex items-center gap-2">
            <button
              onClick={() => setPreviewDarkBar(false)}
              className={`rounded px-2 py-0.5 text-[11px] transition ${
                !previewDarkBar
                  ? "bg-sky-600 text-white dark:bg-sky-500 dark:text-slate-950"
                  : "bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-400"
              }`}
            >
              浅色底预览
            </button>
            <button
              onClick={() => setPreviewDarkBar(true)}
              className={`rounded px-2 py-0.5 text-[11px] transition ${
                previewDarkBar
                  ? "bg-sky-600 text-white dark:bg-sky-500 dark:text-slate-950"
                  : "bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-400"
              }`}
            >
              深色底预览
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
          <h2 className="text-sm font-medium text-slate-800 dark:text-slate-200">基础显示项</h2>

          <div className="flex items-center justify-between">
            <span className="text-xs text-slate-700 dark:text-slate-300">启用任务栏嵌入窗口</span>
            <input
              type="checkbox"
              checked={tb.enabled}
              onChange={(e) => patchTaskbar({ enabled: e.target.checked })}
              className="h-4 w-4 accent-sky-600 dark:accent-sky-500"
            />
          </div>

          <div className="flex items-center justify-between">
            <span className="text-xs text-slate-700 dark:text-slate-300">排列方式</span>
            <div className="flex gap-1.5">
              {(
                [
                  ["two_row", "双行紧凑"],
                  ["single_row", "单行平铺"],
                ] as const
              ).map(([val, lbl]) => (
                <button
                  key={val}
                  onClick={() => patchTaskbar({ layout: val })}
                  className={`rounded-lg px-2.5 py-1 text-xs transition ${
                    tb.layout === val
                      ? "bg-sky-600 font-medium text-white dark:bg-sky-500 dark:text-slate-950"
                      : "bg-slate-100 text-slate-700 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                  }`}
                >
                  {lbl}
                </button>
              ))}
            </div>
          </div>

          <div className="flex items-center justify-between">
            <span className="text-xs text-slate-700 dark:text-slate-300">标签风格</span>
            <div className="flex gap-1.5">
              <button
                onClick={() => patchTaskbar({ label_style: "chinese" })}
                className={`rounded-lg px-2.5 py-1 text-xs transition ${
                  tb.label_style === "chinese"
                    ? "bg-sky-600 font-medium text-white dark:bg-sky-500 dark:text-slate-950"
                    : "bg-slate-100 text-slate-700 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                }`}
              >
                中文 (上传/内存)
              </button>
              <button
                onClick={() => patchTaskbar({ label_style: "compact" })}
                className={`rounded-lg px-2.5 py-1 text-xs transition ${
                  tb.label_style === "compact"
                    ? "bg-sky-600 font-medium text-white dark:bg-sky-500 dark:text-slate-950"
                    : "bg-slate-100 text-slate-700 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                }`}
              >
                极简 (↑/MEM)
              </button>
            </div>
          </div>

          <div className="flex items-center justify-between">
            <span className="text-xs text-slate-700 dark:text-slate-300">停靠基准位置</span>
            <div className="flex gap-1.5">
              <button
                onClick={() => patchTaskbar({ align_right: true })}
                className={`rounded-lg px-2.5 py-1 text-xs transition ${
                  tb.align_right
                    ? "bg-sky-600 font-medium text-white dark:bg-sky-500 dark:text-slate-950"
                    : "bg-slate-100 text-slate-700 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                }`}
              >
                托盘左侧 (右对齐)
              </button>
              <button
                onClick={() => patchTaskbar({ align_right: false })}
                className={`rounded-lg px-2.5 py-1 text-xs transition ${
                  !tb.align_right
                    ? "bg-sky-600 font-medium text-white dark:bg-sky-500 dark:text-slate-950"
                    : "bg-slate-100 text-slate-700 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                }`}
              >
                任务栏左侧
              </button>
            </div>
          </div>

          <div className="pt-1">
            <div className="mb-2 text-xs text-slate-500 dark:text-slate-400">
              勾选需要显示在任务栏的指标
            </div>
            <div className="grid grid-cols-2 gap-2">
              {toggleItems.map((item) => {
                const active = Boolean(tb[item.key]);
                return (
                  <button
                    key={item.key}
                    onClick={() => patchTaskbar({ [item.key]: !active } as Partial<TaskbarConfig>)}
                    className={`flex items-center justify-between rounded-xl border px-3 py-2 text-xs transition ${
                      active
                        ? "border-sky-500/50 bg-sky-500/8 text-slate-900 dark:bg-sky-500/10 dark:text-slate-100"
                        : "border-slate-200 bg-slate-50/70 text-slate-500 hover:border-slate-300 dark:border-slate-800 dark:bg-slate-950/40 dark:text-slate-400 dark:hover:border-slate-700"
                    }`}
                  >
                    <span>{item.label}</span>
                    <span
                      className="h-2.5 w-2.5 rounded-full"
                      style={{
                        backgroundColor: active ? String(tb[item.colorKey]) : "#94A3B8",
                      }}
                    />
                  </button>
                );
              })}
            </div>
          </div>
        </div>

        {/* Font & Position Sliders */}
        <div className="space-y-3.5 rounded-2xl border border-slate-200/80 bg-white p-4 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/70">
          <h2 className="text-sm font-medium text-slate-800 dark:text-slate-200">字体与位置微调</h2>

          <div className="flex items-center justify-between gap-3">
            <span className="text-xs text-slate-700 dark:text-slate-300">字体</span>
            <div className="flex items-center gap-2">
              <select
                value={tb.font_family}
                onChange={(e) => patchTaskbar({ font_family: e.target.value })}
                className="rounded-lg border border-slate-300 bg-white px-2.5 py-1 text-xs text-slate-800 outline-none focus:border-sky-500 dark:border-slate-700 dark:bg-slate-950 dark:text-slate-200"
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
                  className="accent-sky-600 dark:accent-sky-500"
                />
                粗体
              </label>
            </div>
          </div>

          <SliderRow
            label="字号 (pt)"
            value={tb.font_size}
            min={7}
            max={16}
            unit="pt"
            onChange={(v) => patchTaskbar({ font_size: v })}
          />
          <SliderRow
            label="水平偏移 (避开图标或对齐)"
            value={tb.horizontal_offset}
            min={-600}
            max={600}
            unit="px"
            onChange={(v) => patchTaskbar({ horizontal_offset: v })}
          />
          <SliderRow
            label="垂直微调"
            value={tb.vertical_offset}
            min={-12}
            max={12}
            unit="px"
            onChange={(v) => patchTaskbar({ vertical_offset: v })}
          />
          <SliderRow
            label="列间距"
            value={tb.item_spacing}
            min={4}
            max={28}
            unit="px"
            onChange={(v) => patchTaskbar({ item_spacing: v })}
          />
          <SliderRow
            label="背景不透明度 (0=全透明)"
            value={tb.bg_opacity}
            min={0}
            max={240}
            unit=""
            onChange={(v) => patchTaskbar({ bg_opacity: v })}
          />
        </div>
      </div>

      {/* Colors */}
      <div className="rounded-2xl border border-slate-200/80 bg-white p-4 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/70">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
          <h2 className="text-sm font-medium text-slate-800 dark:text-slate-200">配色自定义</h2>
          <div className="flex items-center gap-4">
            <label className="inline-flex cursor-pointer items-center gap-2 text-xs text-slate-700 dark:text-slate-300">
              <input
                type="checkbox"
                checked={tb.uniform_color}
                onChange={(e) => patchTaskbar({ uniform_color: e.target.checked })}
                className="accent-sky-600 dark:accent-sky-500"
              />
              原版统一纯色（浅黑 / 深白）
            </label>
            <label className="inline-flex cursor-pointer items-center gap-2 text-xs text-slate-700 dark:text-slate-300">
              <input
                type="checkbox"
                checked={tb.follow_system_theme}
                onChange={(e) => patchTaskbar({ follow_system_theme: e.target.checked })}
                className="accent-sky-600 dark:accent-sky-500"
              />
              跟随系统深浅色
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
      <span className="font-mono text-sky-600 dark:text-sky-400">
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
      className="w-full accent-sky-600 dark:accent-sky-500"
    />
  </div>
);

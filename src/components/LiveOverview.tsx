import React from "react";
import {
  ArrowDown,
  ArrowUp,
  Cpu,
  HardDrive,
  MemoryStick,
  Monitor,
  Thermometer,
  Wifi,
} from "lucide-react";
import { SpeedUnit, SystemMetrics, formatBytes, formatSpeed } from "../types";

interface Props {
  metrics: SystemMetrics;
  unit: SpeedUnit;
  speedHistory: { up: number; down: number }[];
}

export const LiveOverview: React.FC<Props> = ({ metrics, unit, speedHistory }) => {
  const maxVal = Math.max(
    1024 * 16,
    ...speedHistory.map((p) => Math.max(p.up, p.down))
  );

  const W = 600;
  const H = 120;
  const PAD_Y = 10;

  const getPoints = (selector: (p: { up: number; down: number }) => number) =>
    speedHistory.map((pt, idx) => {
      const x = (idx / Math.max(1, speedHistory.length - 1)) * W;
      const y = H - Math.min(1, selector(pt) / maxVal) * (H - PAD_Y * 2) - PAD_Y;
      return { x, y };
    });

  const buildLinePath = (pts: { x: number; y: number }[]) => {
    if (pts.length < 2) return "";
    return pts
      .map((p, idx) => `${idx === 0 ? "M" : "L"}${p.x.toFixed(1)},${p.y.toFixed(1)}`)
      .join(" ");
  };

  const buildAreaPath = (pts: { x: number; y: number }[]) => {
    if (pts.length < 2) return "";
    const line = buildLinePath(pts);
    const last = pts[pts.length - 1];
    const first = pts[0];
    return `${line} L${last.x.toFixed(1)},${H} L${first.x.toFixed(1)},${H} Z`;
  };

  const downPts = getPoints((p) => p.down);
  const upPts = getPoints((p) => p.up);
  const downLine = buildLinePath(downPts);
  const downArea = buildAreaPath(downPts);
  const upLine = buildLinePath(upPts);
  const upArea = buildAreaPath(upPts);
  const lastDown = downPts[downPts.length - 1];
  const lastUp = upPts[upPts.length - 1];

  const memUsedGb = (metrics.mem_used_bytes / 1024 ** 3).toFixed(1);
  const memTotalGb = (metrics.mem_total_bytes / 1024 ** 3).toFixed(1);

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-slate-900 dark:text-slate-100">
            实时系统监控
          </h1>
          <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
            关闭此窗口后自动释放全部界面内存，任务栏继续以极低占用常驻运行
          </p>
        </div>
        <div className="inline-flex items-center gap-2 rounded-full border border-slate-200/90 bg-white px-3.5 py-1.5 text-xs font-medium text-slate-700 shadow-2xs dark:border-slate-800 dark:bg-slate-900/90 dark:text-slate-300">
          <span className="h-2 w-2 rounded-full bg-emerald-500 shadow-[0_0_6px_rgba(16,185,129,0.6)]" />
          <Wifi className="h-3.5 w-3.5 text-sky-600 dark:text-sky-400" />
          <span className="max-w-[220px] truncate">{metrics.active_adapter_name || "检测中..."}</span>
        </div>
      </div>

      {/* Network Speed Hero + Gradient Area Chart */}
      <div className="overflow-hidden rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/75 dark:shadow-lg">
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
          <div className="flex items-center gap-3.5">
            <div className="flex h-12 w-12 items-center justify-center rounded-2xl bg-gradient-to-br from-[#2563EB]/15 to-[#2563EB]/5 text-[#2563EB] ring-1 ring-[#2563EB]/20 dark:from-blue-500/20 dark:to-blue-500/5 dark:text-blue-400">
              <ArrowUp className="h-5 w-5" />
            </div>
            <div>
              <div className="text-xs font-medium text-slate-500 dark:text-slate-400">实时上传</div>
              <div className="font-mono text-2xl font-bold tracking-tight text-[#2563EB] dark:text-blue-400">
                {formatSpeed(metrics.upload_bps, unit)}
              </div>
              <div className="text-[11px] text-slate-500">
                今日 {formatBytes(metrics.today_upload_bytes)}
              </div>
            </div>
          </div>

          <div className="flex items-center gap-3.5">
            <div className="flex h-12 w-12 items-center justify-center rounded-2xl bg-gradient-to-br from-cyan-500/18 to-teal-500/5 text-cyan-600 ring-1 ring-cyan-500/20 dark:from-cyan-400/20 dark:to-teal-500/5 dark:text-cyan-300">
              <ArrowDown className="h-5 w-5" />
            </div>
            <div>
              <div className="text-xs font-medium text-slate-500 dark:text-slate-400">实时下载</div>
              <div className="font-mono text-2xl font-bold tracking-tight text-cyan-600 dark:text-cyan-300">
                {formatSpeed(metrics.download_bps, unit)}
              </div>
              <div className="text-[11px] text-slate-500">
                今日 {formatBytes(metrics.today_download_bytes)}
              </div>
            </div>
          </div>

          <div className="flex flex-col items-end justify-center text-right">
            <span className="rounded-md bg-slate-100 px-2 py-0.5 font-mono text-[11px] font-medium text-slate-600 dark:bg-slate-800 dark:text-slate-300">
              量程 {formatSpeed(maxVal, unit)}
            </span>
            <div className="mt-2 flex items-center gap-3 text-[11px] text-slate-500 dark:text-slate-400">
              <span className="inline-flex items-center gap-1.5">
                <span className="h-2 w-2 rounded-full bg-cyan-500 dark:bg-cyan-300" /> 下载
              </span>
              <span className="inline-flex items-center gap-1.5">
                <span className="h-2 w-2 rounded-full bg-[#2563EB] dark:bg-blue-400" /> 上传
              </span>
            </div>
          </div>
        </div>

        {/* Gradient SVG Area Chart */}
        <div className="mt-4 overflow-hidden rounded-xl border border-slate-200/75 bg-gradient-to-b from-slate-50/90 to-white p-2 dark:border-slate-800/70 dark:from-slate-950/80 dark:to-slate-950/40">
          <svg viewBox={`0 0 ${W} ${H}`} className="h-32 w-full" preserveAspectRatio="none">
            <defs>
              <linearGradient id="downAreaGrad" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0%" stopColor="#06B6D4" stopOpacity="0.28" />
                <stop offset="100%" stopColor="#06B6D4" stopOpacity="0.01" />
              </linearGradient>
              <linearGradient id="upAreaGrad" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0%" stopColor="#2563EB" stopOpacity="0.24" />
                <stop offset="100%" stopColor="#2563EB" stopOpacity="0.01" />
              </linearGradient>
            </defs>

            <line x1="0" y1="30" x2={W} y2="30" stroke="rgba(100,116,139,0.14)" strokeDasharray="4 4" />
            <line x1="0" y1="60" x2={W} y2="60" stroke="rgba(100,116,139,0.14)" strokeDasharray="4 4" />
            <line x1="0" y1="90" x2={W} y2="90" stroke="rgba(100,116,139,0.14)" strokeDasharray="4 4" />

            {downArea && <path d={downArea} fill="url(#downAreaGrad)" />}
            {upArea && <path d={upArea} fill="url(#upAreaGrad)" />}
            {downLine && (
              <path
                d={downLine}
                fill="none"
                stroke="#06B6D4"
                strokeWidth="2.2"
                strokeLinejoin="round"
                strokeLinecap="round"
              />
            )}
            {upLine && (
              <path
                d={upLine}
                fill="none"
                stroke="#2563EB"
                strokeWidth="2.0"
                strokeLinejoin="round"
                strokeLinecap="round"
              />
            )}
            {lastDown && <circle cx={lastDown.x} cy={lastDown.y} r="3.2" fill="#06B6D4" />}
            {lastUp && <circle cx={lastUp.x} cy={lastUp.y} r="3.0" fill="#2563EB" />}
          </svg>
        </div>
      </div>

      {/* Hardware Ring Gauge Cards */}
      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
        <RingMetricCard
          icon={<Cpu className="h-4 w-4 text-amber-500 dark:text-amber-400" />}
          title="处理器 (CPU)"
          value={`${metrics.cpu_percent.toFixed(1)}%`}
          percent={metrics.cpu_percent}
          strokeColor="#F59E0B"
          subLeft={
            metrics.cpu_temp_c !== null
              ? `封装温度 ${metrics.cpu_temp_c.toFixed(0)}°C`
              : "无驱动模式 (可接入 LHM)"
          }
          subRight="实时总负载"
        />

        <RingMetricCard
          icon={<MemoryStick className="h-4 w-4 text-purple-500 dark:text-purple-400" />}
          title="物理内存 (RAM)"
          value={`${metrics.mem_percent.toFixed(1)}%`}
          percent={metrics.mem_percent}
          strokeColor="#A855F7"
          subLeft={`已用 ${memUsedGb} GB`}
          subRight={`总计 ${memTotalGb} GB`}
        />

        <RingMetricCard
          icon={<Monitor className="h-4 w-4 text-rose-500 dark:text-rose-400" />}
          title={metrics.gpu_name || "图形处理器 (GPU)"}
          value={metrics.gpu_percent !== null ? `${metrics.gpu_percent.toFixed(0)}%` : "N/A"}
          percent={metrics.gpu_percent ?? 0}
          strokeColor="#F43F5E"
          subLeft={
            metrics.gpu_temp_c !== null
              ? `GPU 温度 ${metrics.gpu_temp_c.toFixed(0)}°C`
              : "温度不可用"
          }
          subRight={
            metrics.gpu_mem_used_mb !== null && metrics.gpu_mem_total_mb !== null
              ? `显存 ${(metrics.gpu_mem_used_mb / 1024).toFixed(1)} / ${(metrics.gpu_mem_total_mb / 1024).toFixed(1)} GB`
              : "通用模式"
          }
        />

        <RingMetricCard
          icon={<HardDrive className="h-4 w-4 text-blue-500 dark:text-blue-400" />}
          title="磁盘吞吐 (Disk)"
          value={`${metrics.disk_active_percent.toFixed(0)}%`}
          percent={metrics.disk_active_percent}
          strokeColor="#3B82F6"
          subLeft={`读 ${formatSpeed(metrics.disk_read_bps, "bytes_per_sec")}`}
          subRight={`写 ${formatSpeed(metrics.disk_write_bps, "bytes_per_sec")}`}
        />
      </div>

      {/* Temperature Source Status Bar */}
      <div className="flex items-center justify-between rounded-xl border border-slate-200/80 bg-white/85 px-4 py-2.5 text-xs text-slate-600 shadow-2xs dark:border-slate-800/70 dark:bg-slate-900/55 dark:text-slate-400">
        <div className="flex items-center gap-2">
          <Thermometer className="h-4 w-4 text-orange-500 dark:text-orange-400" />
          <span>硬件温度数据源：{metrics.temp_source}</span>
        </div>
        <span className="rounded-md bg-emerald-500/10 px-2 py-0.5 text-[11px] font-medium text-emerald-700 dark:text-emerald-400">
          零内核驱动 · 免管理员
        </span>
      </div>
    </div>
  );
};

interface CardProps {
  icon: React.ReactNode;
  title: string;
  value: string;
  percent: number;
  strokeColor: string;
  subLeft: string;
  subRight: string;
}

const RingMetricCard: React.FC<CardProps> = ({
  icon,
  title,
  value,
  percent,
  strokeColor,
  subLeft,
  subRight,
}) => {
  const clamped = Math.min(100, Math.max(0, percent));
  const radius = 21;
  const circumference = 2 * Math.PI * radius;
  const offset = circumference - (clamped / 100) * circumference;

  return (
    <div className="flex items-center justify-between gap-4 rounded-2xl border border-slate-200/80 bg-white p-4 shadow-xs transition hover:border-slate-300 dark:border-slate-800/80 dark:bg-slate-900/75 dark:hover:border-slate-700">
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2 text-sm font-medium text-slate-800 dark:text-slate-200">
          {icon}
          <span className="truncate">{title}</span>
        </div>
        <div className="mt-1.5 font-mono text-2xl font-bold tracking-tight text-slate-900 dark:text-slate-100">
          {value}
        </div>
        <div className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-xs text-slate-500 dark:text-slate-400">
          <span>{subLeft}</span>
          <span className="text-slate-300 dark:text-slate-700">·</span>
          <span>{subRight}</span>
        </div>
      </div>

      {/* Circular Ring Gauge */}
      <div className="relative flex h-14 w-14 shrink-0 items-center justify-center">
        <svg className="h-14 w-14 -rotate-90" viewBox="0 0 52 52">
          <circle
            cx="26"
            cy="26"
            r={radius}
            fill="none"
            stroke="currentColor"
            strokeWidth="4.5"
            className="text-slate-100 dark:text-slate-800"
          />
          <circle
            cx="26"
            cy="26"
            r={radius}
            fill="none"
            stroke={strokeColor}
            strokeWidth="4.5"
            strokeLinecap="round"
            strokeDasharray={circumference}
            strokeDashoffset={offset}
            className="transition-all duration-500"
          />
        </svg>
        <span className="absolute font-mono text-[11px] font-semibold text-slate-700 dark:text-slate-300">
          {Math.round(clamped)}%
        </span>
      </div>
    </div>
  );
};

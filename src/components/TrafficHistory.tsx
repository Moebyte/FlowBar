import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { BarChart3, Calendar, RefreshCw, Trash2 } from "lucide-react";
import { TrafficSummary, formatBytes } from "../types";
import { LangCode, TEXT } from "../i18n";

export const TrafficHistory: React.FC<{ lang: LangCode }> = ({ lang }) => {
  const t = TEXT[lang];
  const [days, setDays] = useState<number>(14);
  const [summary, setSummary] = useState<TrafficSummary | null>(null);
  const [hoveredIdx, setHoveredIdx] = useState<number | null>(null);
  const [confirmReset, setConfirmReset] = useState(false);

  const load = async (d: number) => {
    try {
      const res = await invoke<TrafficSummary>("get_traffic_summary", { days: d });
      setSummary(res);
    } catch (e) {
      console.error(e);
    }
  };

  useEffect(() => {
    load(days);
    const timer = setInterval(() => load(days), 5000);
    return () => clearInterval(timer);
  }, [days]);

  const handleClear = async () => {
    if (!confirmReset) {
      setConfirmReset(true);
      setTimeout(() => setConfirmReset(false), 4000);
      return;
    }
    try {
      const res = await invoke<TrafficSummary>("clear_traffic_history");
      setSummary(res);
      setConfirmReset(false);
    } catch (e) {
      console.error(e);
    }
  };

  const records = summary?.daily_records ?? [];
  const maxDaily = Math.max(
    1024 * 1024,
    ...records.map((r) => r.upload_bytes + r.download_bytes)
  );
  const activeRec = hoveredIdx !== null ? records[hoveredIdx] : records[records.length - 1];

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold text-slate-900 dark:text-slate-100">
            {t.history.title}
          </h1>
          <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
            {t.history.subtitle}
          </p>
        </div>
        <div className="flex items-center gap-2">
          {[7, 14, 30].map((d) => (
            <button
              key={d}
              onClick={() => setDays(d)}
              className={`rounded-lg px-2.5 py-1 text-xs font-medium transition ${
                days === d
                  ? "bg-[#2563EB] text-white"
                  : "border border-slate-200 bg-white text-slate-700 hover:bg-slate-50 dark:border-slate-800 dark:bg-slate-900 dark:text-slate-300 dark:hover:bg-slate-800"
              }`}
            >
              {t.history.lastDays(d)}
            </button>
          ))}
          <button
            onClick={() => load(days)}
            className="rounded-lg border border-slate-200 bg-white p-1.5 text-slate-600 hover:bg-slate-50 dark:border-slate-800 dark:bg-slate-900 dark:text-slate-300 dark:hover:bg-slate-800"
            title={t.history.refresh}
          >
            <RefreshCw className="h-3.5 w-3.5" />
          </button>
          <button
            onClick={handleClear}
            className={`inline-flex items-center gap-1 rounded-lg px-2.5 py-1 text-xs font-medium transition ${
              confirmReset
                ? "bg-rose-600 text-white"
                : "border border-slate-200 bg-white text-rose-600 hover:bg-rose-50 dark:border-slate-800 dark:bg-slate-900 dark:text-rose-400 dark:hover:bg-rose-500/10"
            }`}
          >
            <Trash2 className="h-3.5 w-3.5" />
            {confirmReset ? t.history.confirmClear : t.history.clear}
          </button>
        </div>
      </div>

      <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
        <SummaryCard
          title={t.history.todayTotal}
          total={formatBytes((summary?.today_upload ?? 0) + (summary?.today_download ?? 0))}
          up={formatBytes(summary?.today_upload ?? 0)}
          down={formatBytes(summary?.today_download ?? 0)}
          accent="text-[#2563EB] dark:text-blue-400"
        />
        <SummaryCard
          title={t.history.monthTotal}
          total={formatBytes((summary?.month_upload ?? 0) + (summary?.month_download ?? 0))}
          up={formatBytes(summary?.month_upload ?? 0)}
          down={formatBytes(summary?.month_download ?? 0)}
          accent="text-cyan-600 dark:text-cyan-300"
        />
        <SummaryCard
          title={t.history.allTotal}
          total={formatBytes((summary?.total_upload ?? 0) + (summary?.total_download ?? 0))}
          up={formatBytes(summary?.total_upload ?? 0)}
          down={formatBytes(summary?.total_download ?? 0)}
          accent="text-purple-600 dark:text-purple-400"
        />
      </div>

      <div className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/70">
        <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2 text-sm font-medium text-slate-800 dark:text-slate-200">
            <BarChart3 className="h-4 w-4 text-[#2563EB] dark:text-blue-400" />
            <span>{t.history.dailyTrend}</span>
          </div>
          {activeRec && (
            <div className="flex items-center gap-4 text-xs">
              <span className="inline-flex items-center gap-1 text-slate-700 dark:text-slate-300">
                <Calendar className="h-3.5 w-3.5 text-slate-400" />
                {activeRec.date}
              </span>
              <span className="text-cyan-600 dark:text-cyan-300">
                ↓ {formatBytes(activeRec.download_bytes)}
              </span>
              <span className="text-[#2563EB] dark:text-blue-400">
                ↑ {formatBytes(activeRec.upload_bytes)}
              </span>
            </div>
          )}
        </div>

        <div className="flex h-48 items-end gap-1.5 rounded-xl border border-slate-200/80 bg-slate-50/90 px-3 pt-4 pb-2 dark:border-slate-800/70 dark:bg-slate-950/60">
          {records.map((rec, idx) => {
            const total = rec.upload_bytes + rec.download_bytes;
            const totalPct = Math.max(total > 0 ? 4 : 1, (total / maxDaily) * 100);
            const upRatio = total > 0 ? (rec.upload_bytes / total) * 100 : 0;
            const isHovered = hoveredIdx === idx;
            return (
              <div
                key={rec.date}
                onMouseEnter={() => setHoveredIdx(idx)}
                onMouseLeave={() => setHoveredIdx(null)}
                className="group flex h-full flex-1 flex-col items-center justify-end gap-1.5"
              >
                <div className="flex w-full flex-1 items-end justify-center">
                  <div
                    className={`flex w-full max-w-[26px] flex-col overflow-hidden rounded-t-md transition-all ${
                      isHovered ? "ring-2 ring-[#2563EB]/70" : "opacity-90 hover:opacity-100"
                    }`}
                    style={{ height: `${totalPct}%` }}
                  >
                    <div className="w-full bg-[#2563EB] dark:bg-blue-400" style={{ height: `${upRatio}%` }} />
                    <div className="w-full flex-1 bg-cyan-500 dark:bg-cyan-300" />
                  </div>
                </div>
                <span className="text-[10px] text-slate-500 group-hover:text-slate-900 dark:group-hover:text-slate-200">
                  {rec.date.slice(5)}
                </span>
              </div>
            );
          })}
        </div>
      </div>

      <div className="overflow-hidden rounded-2xl border border-slate-200/80 bg-white shadow-xs dark:border-slate-800/80 dark:bg-slate-900/70">
        <table className="w-full text-left text-xs">
          <thead className="border-b border-slate-200 bg-slate-50 text-slate-500 dark:border-slate-800 dark:bg-slate-900/90 dark:text-slate-400">
            <tr>
              <th className="px-4 py-2.5 font-medium">{t.history.colDate}</th>
              <th className="px-4 py-2.5 font-medium">{t.history.colDown}</th>
              <th className="px-4 py-2.5 font-medium">{t.history.colUp}</th>
              <th className="px-4 py-2.5 text-right font-medium">{t.history.colTotal}</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100 dark:divide-slate-800/60">
            {[...records]
              .reverse()
              .slice(0, 10)
              .map((rec) => (
                <tr key={rec.date} className="hover:bg-slate-50 dark:hover:bg-slate-800/40">
                  <td className="px-4 py-2 font-mono text-slate-700 dark:text-slate-300">
                    {rec.date}
                  </td>
                  <td className="px-4 py-2 font-mono text-cyan-600 dark:text-cyan-300">
                    {formatBytes(rec.download_bytes)}
                  </td>
                  <td className="px-4 py-2 font-mono text-[#2563EB] dark:text-blue-400">
                    {formatBytes(rec.upload_bytes)}
                  </td>
                  <td className="px-4 py-2 text-right font-mono font-medium text-slate-800 dark:text-slate-200">
                    {formatBytes(rec.upload_bytes + rec.download_bytes)}
                  </td>
                </tr>
              ))}
          </tbody>
        </table>
      </div>
    </div>
  );
};

const SummaryCard: React.FC<{
  title: string;
  total: string;
  up: string;
  down: string;
  accent: string;
}> = ({ title, total, up, down, accent }) => (
  <div className="rounded-2xl border border-slate-200/80 bg-white p-4 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/70">
    <div className="text-xs text-slate-500 dark:text-slate-400">{title}</div>
    <div className={`mt-1 font-mono text-2xl font-bold ${accent}`}>{total}</div>
    <div className="mt-2 flex items-center justify-between text-xs text-slate-500 dark:text-slate-400">
      <span>↓ {down}</span>
      <span>↑ {up}</span>
    </div>
  </div>
);

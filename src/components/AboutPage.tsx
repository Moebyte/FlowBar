import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  CheckCircle2,
  CloudDownload,
  ExternalLink,
  Github,
  Heart,
  RefreshCw,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import { AppConfig } from "../types";
import { FlowBarIcon, FlowBarWordmark, MoebyteBadge } from "./BrandLogos";

interface RuntimeInfo {
  version: string;
  config_path: string;
  is_portable: boolean;
}

interface UpdateResult {
  status: "idle" | "checking" | "up_to_date" | "available" | "error";
  latestVersion?: string;
  releaseUrl?: string;
  notes?: string;
  message?: string;
}

interface Props {
  config: AppConfig;
  onUpdate: (next: AppConfig) => void;
}

function compareSemver(a: string, b: string): number {
  const pa = a.replace(/^v/i, "").split(".").map((n) => parseInt(n, 10) || 0);
  const pb = b.replace(/^v/i, "").split(".").map((n) => parseInt(n, 10) || 0);
  for (let i = 0; i < Math.max(pa.length, pb.length, 3); i++) {
    const va = pa[i] ?? 0;
    const vb = pb[i] ?? 0;
    if (va !== vb) return va > vb ? 1 : -1;
  }
  return 0;
}

export const AboutPage: React.FC<Props> = ({ config, onUpdate }) => {
  const [runtime, setRuntime] = useState<RuntimeInfo | null>(null);
  const [repoDraft, setRepoDraft] = useState(config.general.update_repo || "Moebyte/FlowBar");
  const [updateState, setUpdateState] = useState<UpdateResult>({ status: "idle" });

  useEffect(() => {
    setRepoDraft(config.general.update_repo || "Moebyte/FlowBar");
  }, [config.general.update_repo]);

  useEffect(() => {
    invoke<RuntimeInfo>("get_runtime_info")
      .then(setRuntime)
      .catch(() => {});
  }, []);

  const currentVersion = runtime?.version || "0.1.0";
  const repoSlug = (config.general.update_repo || "Moebyte/FlowBar").trim();

  const openUrl = (url: string) => {
    invoke("open_external_url", { url }).catch(console.error);
  };

  const handleSaveRepo = () => {
    const cleaned = repoDraft.trim().replace(/^https?:\/\/github\.com\//i, "").replace(/\/+$/, "");
    onUpdate({
      ...config,
      general: { ...config.general, update_repo: cleaned || "Moebyte/FlowBar" },
    });
  };

  const handleCheckUpdate = async () => {
    const targetRepo = (repoDraft.trim() || repoSlug)
      .replace(/^https?:\/\/github\.com\//i, "")
      .replace(/\/+$/, "");
    if (!targetRepo.includes("/")) {
      setUpdateState({
        status: "error",
        message: "仓库格式应为 用户名/仓库名（例如 Moebyte/FlowBar）",
      });
      return;
    }

    setUpdateState({ status: "checking" });
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), 8000);

    try {
      const resp = await fetch(`https://api.github.com/repos/${targetRepo}/releases/latest`, {
        headers: { Accept: "application/vnd.github+json" },
        signal: controller.signal,
      });
      clearTimeout(timer);

      if (resp.status === 404) {
        setUpdateState({
          status: "error",
          message: `尚未在 GitHub (${targetRepo}) 检测到已发布的 Release 版本`,
        });
        return;
      }
      if (!resp.ok) {
        setUpdateState({
          status: "error",
          message: `检查更新失败（HTTP ${resp.status}），请稍后重试`,
        });
        return;
      }

      const data = (await resp.json()) as {
        tag_name?: string;
        html_url?: string;
        body?: string;
      };
      const latest = (data.tag_name || "").trim();
      if (!latest) {
        setUpdateState({ status: "error", message: "未解析到有效版本号" });
        return;
      }

      if (compareSemver(latest, currentVersion) > 0) {
        setUpdateState({
          status: "available",
          latestVersion: latest,
          releaseUrl: data.html_url || `https://github.com/${targetRepo}/releases/latest`,
          notes: (data.body || "").slice(0, 320),
        });
      } else {
        setUpdateState({
          status: "up_to_date",
          latestVersion: latest,
          message: `当前 v${currentVersion} 已是最新版本`,
        });
      }
    } catch {
      clearTimeout(timer);
      setUpdateState({
        status: "error",
        message: "连接 GitHub 超时或网络不可达，请检查网络/代理设置",
      });
    }
  };

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-xl font-semibold tracking-tight text-slate-900 dark:text-slate-100">
          关于 FlowBar
        </h1>
        <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
          版本信息、出品方、在线更新与开源致谢
        </p>
      </div>

      {/* Product Hero Card */}
      <div className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/75">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-4">
            <FlowBarIcon className="h-14 w-14 shrink-0 drop-shadow-sm" />
            <div>
              <div className="flex items-center gap-2.5">
                <FlowBarWordmark className="text-2xl" />
                <span className="rounded-full bg-[#2563EB]/10 px-2.5 py-0.5 font-mono text-xs font-semibold text-[#2563EB] dark:bg-blue-500/20 dark:text-blue-300">
                  v{currentVersion}
                </span>
                {runtime && (
                  <span className="rounded-full border border-slate-200 bg-slate-50 px-2.5 py-0.5 text-[11px] text-slate-600 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300">
                    {runtime.is_portable ? "绿色便携版" : "标准安装版"}
                  </span>
                )}
              </div>
              <p className="mt-1 text-xs text-slate-600 dark:text-slate-400">
                轻量、零内核驱动、单文件双进程隔离的 Windows 10 / 11 任务栏系统与网络监控工具
              </p>
            </div>
          </div>

          <button
            onClick={() => openUrl(`https://github.com/${repoSlug}`)}
            className="inline-flex items-center gap-1.5 rounded-xl border border-slate-200 bg-slate-50 px-3.5 py-2 text-xs font-medium text-slate-700 transition hover:bg-slate-100 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
          >
            <Github className="h-4 w-4" />
            <span>项目主页</span>
            <ExternalLink className="h-3 w-3 opacity-60" />
          </button>
        </div>

        {/* Publisher Strip */}
        <div className="mt-5 flex flex-wrap items-center justify-between gap-4 rounded-xl border border-blue-500/15 bg-gradient-to-r from-blue-50/80 via-cyan-50/40 to-transparent px-4 py-3.5 dark:border-blue-500/20 dark:from-blue-950/40 dark:via-slate-900/40 dark:to-transparent">
          <div className="flex items-center gap-3.5">
            <MoebyteBadge />
            <div className="h-6 w-px bg-slate-200 dark:bg-slate-700" />
            <div>
              <div className="text-xs font-semibold text-slate-800 dark:text-slate-200">
                出品方 / Publisher
              </div>
              <div className="text-[11px] text-slate-500 dark:text-slate-400">
                Designed &amp; Built by Moebyte · MIT Open Source License
              </div>
            </div>
          </div>
          <span className="inline-flex items-center gap-1.5 rounded-lg bg-white/90 px-2.5 py-1 text-[11px] font-medium text-[#2563EB] shadow-2xs ring-1 ring-blue-500/15 dark:bg-slate-900/90 dark:text-blue-300">
            <ShieldCheck className="h-3.5 w-3.5" />
            Rust + Win32 + Tauri v2
          </span>
        </div>
      </div>

      {/* Online Update Card */}
      <div className="space-y-4 rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/75">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <div className="flex items-center gap-2 text-sm font-medium text-slate-900 dark:text-slate-100">
              <CloudDownload className="h-4 w-4 text-[#2563EB] dark:text-blue-400" />
              <span>在线检查更新</span>
            </div>
            <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
              通过 GitHub Releases API 检测新版本（自动跟随系统网络代理）
            </p>
          </div>
          <button
            onClick={handleCheckUpdate}
            disabled={updateState.status === "checking"}
            className="inline-flex items-center gap-1.5 rounded-xl bg-[#2563EB] px-4 py-2 text-xs font-medium text-white shadow-xs transition hover:bg-blue-700 disabled:opacity-60"
          >
            <RefreshCw
              className={`h-3.5 w-3.5 ${updateState.status === "checking" ? "animate-spin" : ""}`}
            />
            <span>{updateState.status === "checking" ? "正在检查..." : "检查更新"}</span>
          </button>
        </div>

        {/* Update Status Banner */}
        {updateState.status === "up_to_date" && (
          <div className="flex items-center gap-2 rounded-xl border border-emerald-500/30 bg-emerald-50/70 px-3.5 py-2.5 text-xs text-emerald-700 dark:bg-emerald-500/10 dark:text-emerald-300">
            <CheckCircle2 className="h-4 w-4 shrink-0" />
            <span>{updateState.message}</span>
          </div>
        )}

        {updateState.status === "available" && (
          <div className="space-y-2.5 rounded-xl border border-blue-500/30 bg-blue-50/70 p-3.5 dark:bg-blue-500/10">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2 text-xs font-semibold text-[#2563EB] dark:text-blue-300">
                <Sparkles className="h-4 w-4" />
                <span>发现新版本 {updateState.latestVersion}！</span>
              </div>
              {updateState.releaseUrl && (
                <button
                  onClick={() => openUrl(updateState.releaseUrl!)}
                  className="inline-flex items-center gap-1 rounded-lg bg-[#2563EB] px-3 py-1 text-xs font-medium text-white hover:bg-blue-700"
                >
                  <span>前往下载</span>
                  <ExternalLink className="h-3 w-3" />
                </button>
              )}
            </div>
            {updateState.notes && (
              <p className="whitespace-pre-wrap text-[11px] leading-relaxed text-slate-600 dark:text-slate-300">
                {updateState.notes}
              </p>
            )}
          </div>
        )}

        {updateState.status === "error" && (
          <div className="rounded-xl border border-amber-500/30 bg-amber-50/70 px-3.5 py-2.5 text-xs text-amber-800 dark:bg-amber-500/10 dark:text-amber-300">
            {updateState.message}
          </div>
        )}

        {/* Update Repo Setting */}
        <div className="flex flex-wrap items-center gap-2 border-t border-slate-100 pt-3 dark:border-slate-800">
          <span className="text-xs text-slate-500 dark:text-slate-400">更新源仓库：</span>
          <input
            type="text"
            value={repoDraft}
            onChange={(e) => setRepoDraft(e.target.value)}
            placeholder="owner/repo (如 Moebyte/FlowBar)"
            className="min-w-[200px] flex-1 rounded-lg border border-slate-200 bg-slate-50 px-2.5 py-1 font-mono text-xs text-slate-800 outline-none focus:border-[#2563EB] dark:border-slate-700 dark:bg-slate-950 dark:text-slate-200"
          />
          <button
            onClick={handleSaveRepo}
            className="rounded-lg border border-slate-200 bg-white px-3 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
          >
            保存源
          </button>
        </div>
      </div>

      {/* Credits & License */}
      <div className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800/80 dark:bg-slate-900/75">
        <div className="flex items-center gap-2 text-sm font-medium text-slate-800 dark:text-slate-200">
          <Heart className="h-4 w-4 text-rose-500" />
          <span>开源致谢</span>
        </div>
        <p className="mt-2 text-xs leading-relaxed text-slate-600 dark:text-slate-400">
          本项目灵感来源于优秀的 Windows 开源系统监控软件{" "}
          <button
            onClick={() => openUrl("https://github.com/zhongyang219/TrafficMonitor")}
            className="font-medium text-[#2563EB] underline-offset-2 hover:underline dark:text-blue-400"
          >
            zhongyang219/TrafficMonitor
          </button>
          ，基于 Rust 重新架构并做精简化与双进程内存隔离。采用 MIT 协议开源发布，欢迎自由使用与反馈。
        </p>
      </div>
    </div>
  );
};

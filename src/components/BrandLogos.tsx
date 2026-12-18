import React from "react";

export const FlowBarIcon: React.FC<{ className?: string }> = ({ className = "h-8 w-8" }) => (
  <svg viewBox="0 0 128 128" fill="none" className={className} aria-label="FlowBar Icon">
    <rect x="4" y="4" width="120" height="120" rx="32" fill="#2563EB" />
    <rect x="52" y="56" width="44" height="15" rx="7.5" fill="#A5F3FC" />
    <rect x="52" y="80" width="28" height="15" rx="7.5" fill="#A5F3FC" />
    <path
      d="M36 91 V42 C36 37.5 39.5 34 44 34 H90"
      stroke="#FFFFFF"
      strokeWidth="15"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </svg>
);

export const FlowBarWordmark: React.FC<{ className?: string }> = ({ className = "text-base" }) => (
  <span className={`font-extrabold tracking-tight ${className}`}>
    <span className="text-[#172B4D] dark:text-slate-100">Flow</span>
    <span className="text-[#2563EB] dark:text-blue-400">Bar</span>
  </span>
);

export const MoebyteBadge: React.FC<{ compact?: boolean }> = ({ compact = false }) => (
  <div className="inline-flex items-center gap-2">
    <svg
      viewBox="0 0 128 128"
      fill="none"
      className={compact ? "h-5 w-5" : "h-9 w-9"}
      aria-label="Moebyte Brand Icon"
    >
      <rect x="4" y="4" width="120" height="120" rx="32" fill="#2563EB" />
      {/* Right mint-cyan ribbon leg of M */}
      <path
        d="M64 72 L86 44 C90 39 98 42 98 49 V88"
        stroke="#A5F3FC"
        strokeWidth="18"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      {/* Left pure white overlapping ribbon leg of M */}
      <path
        d="M30 88 V49 C30 42 38 39 42 44 L66 74"
        stroke="#FFFFFF"
        strokeWidth="18"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
    <span className={`font-extrabold tracking-tight ${compact ? "text-xs" : "text-lg"}`}>
      <span className="text-[#172B4D] dark:text-slate-100">Moe</span>
      <span className="text-[#2563EB] dark:text-blue-400">byte</span>
    </span>
  </div>
);

import React, { useEffect, useRef, useState } from "react";
import { Check, Pipette } from "lucide-react";
import { useTranslation } from "react-i18next";
import { SettingContainer } from "../ui/SettingContainer";
import { useSettings } from "@/hooks/useSettings";
import {
  ACCENT_PRESETS,
  accentTokens,
  DEFAULT_ACCENT,
  normalizeAccent,
} from "@/lib/utils/accent";
import { applyAccent } from "@/lib/utils/theme";

interface AccentColorProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

/** Dragging in the color window reports dozens of colors a second. */
const SAVE_DELAY_MS = 250;

const swatch =
  "grid size-[26px] cursor-pointer place-items-center rounded-full border border-line-strong transition-transform hover:scale-110 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-text focus-visible:ring-offset-2 focus-visible:ring-offset-background";
const picked = "ring-2 ring-text ring-offset-2 ring-offset-background";

const inkOn = (color: string) =>
  accentTokens(color)["--color-on-accent"] ?? "#17200a";

export const AccentColor: React.FC<AccentColorProps> = ({
  descriptionMode = "tooltip",
  grouped = false,
}) => {
  const { t } = useTranslation();
  const { settings, updateSetting } = useSettings();
  const saved = normalizeAccent(settings?.accent_color) ?? DEFAULT_ACCENT;
  // The color shown while its save is still waiting.
  const [draft, setDraft] = useState<string | null>(null);
  const pending = useRef<{ timer: number; save: () => void } | null>(null);
  const current = draft ?? saved;
  const isPreset = ACCENT_PRESETS.some((preset) => preset.color === current);

  // Leaving the page must not lose the last color.
  useEffect(
    () => () => {
      if (pending.current) {
        window.clearTimeout(pending.current.timer);
        pending.current.save();
      }
    },
    [],
  );

  const choose = (value: string, delay: number) => {
    const color = normalizeAccent(value);
    if (!color) return;
    applyAccent(color);
    setDraft(color);
    if (pending.current) window.clearTimeout(pending.current.timer);
    const save = () => {
      pending.current = null;
      void updateSetting("accent_color", color).then(() =>
        setDraft((now) => (now === color ? null : now)),
      );
    };
    pending.current = { timer: window.setTimeout(save, delay), save };
  };

  return (
    <SettingContainer
      title={t("theme.accent.title")}
      description={t("theme.accent.description")}
      descriptionMode={descriptionMode}
      grouped={grouped}
    >
      <div className="flex flex-wrap items-center justify-end gap-[10px] py-1">
        {ACCENT_PRESETS.map(({ id, color }) => (
          <button
            key={id}
            type="button"
            title={t(`theme.accent.presets.${id}`)}
            aria-label={t(`theme.accent.presets.${id}`)}
            aria-pressed={current === color}
            onClick={() => choose(color, 0)}
            className={`${swatch} ${current === color ? picked : ""}`}
            style={{ backgroundColor: color }}
          >
            {current === color && (
              <Check size={14} strokeWidth={3} color={inkOn(color)} />
            )}
          </button>
        ))}
        <label
          title={t("theme.accent.custom")}
          className={`relative ${swatch} focus-within:ring-2 focus-within:ring-text focus-within:ring-offset-2 focus-within:ring-offset-background ${isPreset ? "" : picked}`}
          style={
            isPreset
              ? {
                  background:
                    "conic-gradient(#f87171, #facc15, #4ade80, #38bdf8, #a78bfa, #f472b6, #f87171)",
                }
              : { backgroundColor: current }
          }
        >
          <Pipette
            size={13}
            strokeWidth={2.5}
            color={isPreset ? "#17200a" : inkOn(current)}
          />
          <input
            type="color"
            aria-label={t("theme.accent.custom")}
            value={current}
            onChange={(event) => choose(event.target.value, SAVE_DELAY_MS)}
            className="absolute inset-0 size-full cursor-pointer opacity-0"
          />
        </label>
      </div>
    </SettingContainer>
  );
};

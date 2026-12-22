import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type ShakeAction, type ShakeStrength } from "@/bindings";
import { useOsType } from "@/hooks/useOsType";
import { usePressAway } from "@/hooks/usePressAway";
import { useSettings } from "@/hooks/useSettings";
import { useShortcutCapture } from "@/hooks/useShortcutCapture";
import { formatKeyCombination } from "@/lib/utils/keyboard";
import { Dropdown } from "../../ui/Dropdown";
import { SettingContainer } from "../../ui/SettingContainer";
import { SettingsGroup } from "../../ui/SettingsGroup";

const ACTIONS: ShakeAction[] = [
  "none",
  "undo",
  "backspace",
  "delete",
  "paste",
  "paste_last",
  "shortcut",
];
const STRENGTHS: ShakeStrength[] = ["gentle", "normal", "hard"];

type ActionKey = "shake_after_paste" | "shake_anytime";

/** The keys a shake presses; click to record others. */
const ShakeShortcut: React.FC<{
  settingKey: `${ActionKey}_shortcut`;
  /** Start recording right away: the user just chose "Custom shortcut". */
  recordNow: boolean;
}> = ({ settingKey, recordNow }) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting } = useSettings();
  const osType = useOsType();
  const ref = useRef<HTMLButtonElement | null>(null);
  const shortcut = getSetting(settingKey) ?? "";

  const { capturing, partial, start, cancel } = useShortcutCapture(
    settingKey,
    osType,
    {
      save: async (keys) => {
        const result = await commands.changeShakeSetting(settingKey, keys);
        if (result.status === "error") throw new Error(result.error);
        await updateSetting(settingKey, keys);
      },
    },
  );
  usePressAway(capturing, ref, cancel);

  const started = useRef(false);
  useEffect(() => {
    if (!recordNow || started.current) return;
    started.current = true;
    void start();
  }, [recordNow, start]);

  const label = capturing
    ? partial
      ? formatKeyCombination(partial, osType)
      : t("settings.general.shortcut.pressKeys")
    : shortcut
      ? formatKeyCombination(shortcut, osType)
      : t("settings.pasting.shake.chooseKeys");

  return (
    <button
      type="button"
      ref={ref}
      onClick={() => void start()}
      className={`shrink-0 cursor-pointer rounded-md border px-2 py-[5px] text-sm font-semibold focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary ${
        capturing || !shortcut
          ? "border-logo-primary bg-logo-primary/20"
          : "border-line-strong bg-wash hover:border-logo-primary hover:bg-logo-primary/10"
      }`}
    >
      {label}
    </button>
  );
};

/** One slot: when, and what a shake does then. */
const ShakeSlot: React.FC<{ settingKey: ActionKey }> = ({ settingKey }) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting } = useSettings();
  const [justChosen, setJustChosen] = useState(false);
  const action = getSetting(settingKey) ?? "none";
  const shortcutKey = `${settingKey}_shortcut` as const;

  const choose = (value: string) => {
    setJustChosen(value === "shortcut" && !getSetting(shortcutKey));
    void updateSetting(settingKey, value as ShakeAction);
  };

  return (
    <SettingContainer
      title={t(`settings.pasting.shake.${settingKey}.title`)}
      description={t(`settings.pasting.shake.${settingKey}.description`)}
      descriptionMode="tooltip"
      grouped
    >
      <div className="flex items-center gap-2">
        {action === "shortcut" && (
          <ShakeShortcut settingKey={shortcutKey} recordNow={justChosen} />
        )}
        <Dropdown
          options={ACTIONS.map((value) => ({
            value,
            label: t(`settings.pasting.shake.actions.${value}`),
          }))}
          selectedValue={action}
          onSelect={choose}
        />
      </div>
    </SettingContainer>
  );
};

const ShakeStrengthSetting: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting } = useSettings();
  return (
    <SettingContainer
      title={t("settings.pasting.shake.strength.title")}
      description={t("settings.pasting.shake.strength.description")}
      descriptionMode="tooltip"
      grouped
    >
      <Dropdown
        options={STRENGTHS.map((value) => ({
          value,
          label: t(`settings.pasting.shake.strength.options.${value}`),
        }))}
        selectedValue={getSetting("shake_strength") ?? "normal"}
        onSelect={(value) =>
          void updateSetting("shake_strength", value as ShakeStrength)
        }
      />
    </SettingContainer>
  );
};

/** What shaking the mouse does. Windows only, like the watcher behind it. */
export const MouseShake: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const osType = useOsType();
  if (osType !== "windows") return null;

  const used =
    (getSetting("shake_after_paste") ?? "none") !== "none" ||
    (getSetting("shake_anytime") ?? "none") !== "none";

  return (
    <SettingsGroup
      title={t("settings.pasting.shake.title")}
      description={t("settings.pasting.shake.description")}
    >
      <ShakeSlot settingKey="shake_after_paste" />
      <ShakeSlot settingKey="shake_anytime" />
      {used && <ShakeStrengthSetting />}
    </SettingsGroup>
  );
};

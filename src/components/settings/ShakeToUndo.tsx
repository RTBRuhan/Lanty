import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";
import { useOsType } from "../../hooks/useOsType";

interface ShakeToUndoToggleProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

export const ShakeToUndoToggle: React.FC<ShakeToUndoToggleProps> = ({
  descriptionMode = "tooltip",
  grouped = false,
}) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const osType = useOsType();

  // Watching the pointer and sending keys is Windows-only.
  if (osType !== "windows") {
    return null;
  }

  return (
    <ToggleSwitch
      checked={getSetting("shake_to_undo") ?? false}
      onChange={(enabled) => updateSetting("shake_to_undo", enabled)}
      isUpdating={isUpdating("shake_to_undo")}
      label={t("settings.advanced.shakeToUndo.title")}
      description={t("settings.advanced.shakeToUndo.description")}
      descriptionMode={descriptionMode}
      grouped={grouped}
    />
  );
};

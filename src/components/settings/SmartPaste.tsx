import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";
import { useOsType } from "../../hooks/useOsType";

interface SmartPasteToggleProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

export const SmartPasteToggle: React.FC<SmartPasteToggleProps> = ({
  descriptionMode = "tooltip",
  grouped = false,
}) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const osType = useOsType();

  // Finding and focusing text boxes uses UI Automation.
  if (osType !== "windows") {
    return null;
  }

  return (
    <ToggleSwitch
      checked={getSetting("smart_paste") ?? true}
      onChange={(enabled) => updateSetting("smart_paste", enabled)}
      isUpdating={isUpdating("smart_paste")}
      label={t("settings.advanced.smartPaste.title")}
      description={t("settings.advanced.smartPaste.description")}
      descriptionMode={descriptionMode}
      grouped={grouped}
    />
  );
};

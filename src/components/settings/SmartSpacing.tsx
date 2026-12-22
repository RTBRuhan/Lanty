import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";
import { useOsType } from "../../hooks/useOsType";

interface SmartSpacingToggleProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

export const SmartSpacingToggle: React.FC<SmartSpacingToggleProps> = ({
  descriptionMode = "tooltip",
  grouped = false,
}) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const osType = useOsType();

  // Reading around the cursor uses UI Automation.
  if (osType !== "windows") {
    return null;
  }

  return (
    <ToggleSwitch
      checked={getSetting("smart_spacing") ?? true}
      onChange={(enabled) => updateSetting("smart_spacing", enabled)}
      isUpdating={isUpdating("smart_spacing")}
      label={t("settings.pasting.smartSpacing.title")}
      description={t("settings.pasting.smartSpacing.description")}
      descriptionMode={descriptionMode}
      grouped={grouped}
    />
  );
};

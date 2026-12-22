import React from "react";
import { useTranslation } from "react-i18next";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { AppendTrailingSpace } from "../AppendTrailingSpace";
import { AutoSubmit } from "../AutoSubmit";
import { ClipboardHandlingSetting } from "../ClipboardHandling";
import { PasteMethodSetting } from "../PasteMethod";
import { SmartPasteToggle } from "../SmartPaste";
import { SmartSpacingToggle } from "../SmartSpacing";
import { TypingToolSetting } from "../TypingTool";
import { MouseShake } from "./MouseShake";

/** Everything about how the text gets into the user's app. */
export const PastingSettings: React.FC = () => {
  const { t } = useTranslation();
  return (
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <SettingsGroup title={t("settings.pasting.fit.title")}>
        <SmartPasteToggle descriptionMode="tooltip" grouped={true} />
        <SmartSpacingToggle descriptionMode="tooltip" grouped={true} />
        <AppendTrailingSpace descriptionMode="tooltip" grouped={true} />
      </SettingsGroup>

      <MouseShake />

      <SettingsGroup title={t("settings.pasting.method.title")}>
        <PasteMethodSetting descriptionMode="tooltip" grouped={true} />
        <TypingToolSetting descriptionMode="tooltip" grouped={true} />
        <ClipboardHandlingSetting descriptionMode="tooltip" grouped={true} />
        <AutoSubmit descriptionMode="tooltip" grouped={true} />
      </SettingsGroup>
    </div>
  );
};

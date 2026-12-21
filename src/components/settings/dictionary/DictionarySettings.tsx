import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { ArrowRight, X } from "lucide-react";
import { commands, type LearnedWord } from "@/bindings";
import { notify } from "@/stores/noticeStore";
import { useSettings } from "@/hooks/useSettings";
import { useOsType } from "@/hooks/useOsType";
import { isComposingKeyEvent } from "@/lib/utils/keyboard";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingContainer } from "../../ui/SettingContainer";
import { ToggleSwitch } from "../../ui/ToggleSwitch";
import { Input } from "../../ui/Input";
import { Button } from "../../ui/Button";
import { CustomWords } from "../CustomWords";

const useLearnedWords = () => {
  const [words, setWords] = useState<LearnedWord[]>([]);
  const reload = useCallback(async () => {
    setWords(await commands.getLearnedWords());
  }, []);
  useEffect(() => {
    void reload();
    const unlisten = listen("learned-words-changed", () => void reload());
    return () => {
      void unlisten.then((stop) => stop());
    };
  }, [reload]);
  return words;
};

const LearnToggle: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  return (
    <ToggleSwitch
      checked={getSetting("learn_corrections") ?? true}
      onChange={(enabled) => updateSetting("learn_corrections", enabled)}
      isUpdating={isUpdating("learn_corrections")}
      label={t("settings.dictionary.learn.title")}
      description={t("settings.dictionary.learn.description")}
      descriptionMode="tooltip"
      grouped
    />
  );
};

const AddWord: React.FC = () => {
  const { t } = useTranslation();
  const [heard, setHeard] = useState("");
  const [written, setWritten] = useState("");
  const ready = heard.trim() !== "" && written.trim() !== "";

  const add = async () => {
    if (!ready) return;
    const result = await commands.addLearnedWord(heard, written);
    if (result.status === "error") {
      notify({ title: result.error });
      return;
    }
    setHeard("");
    setWritten("");
  };
  const onKeyDown = (e: React.KeyboardEvent) => {
    if (isComposingKeyEvent(e.nativeEvent) || e.key !== "Enter") return;
    e.preventDefault();
    void add();
  };

  return (
    <SettingContainer
      title={t("settings.dictionary.add.title")}
      description={t("settings.dictionary.add.description")}
      descriptionMode="tooltip"
      grouped
    >
      <div className="flex items-center gap-2">
        <Input
          type="text"
          variant="compact"
          className="w-32"
          value={heard}
          onChange={(e) => setHeard(e.target.value)}
          onKeyDown={onKeyDown}
          placeholder={t("settings.dictionary.add.heard")}
          aria-label={t("settings.dictionary.add.heard")}
        />
        <ArrowRight size={16} className="shrink-0 text-ink-3" />
        <Input
          type="text"
          variant="compact"
          className="w-32"
          value={written}
          onChange={(e) => setWritten(e.target.value)}
          onKeyDown={onKeyDown}
          placeholder={t("settings.dictionary.add.written")}
          aria-label={t("settings.dictionary.add.written")}
        />
        <Button
          variant="primary"
          size="md"
          disabled={!ready}
          onClick={() => void add()}
        >
          {t("settings.dictionary.add.button")}
        </Button>
      </div>
    </SettingContainer>
  );
};

const LearnedList: React.FC<{ words: LearnedWord[] }> = ({ words }) => {
  const { t } = useTranslation();
  if (words.length === 0) {
    return (
      <p className="px-5 py-4 text-sm text-ink-2">
        {t("settings.dictionary.empty")}
      </p>
    );
  }
  return (
    <ul className="max-h-72 overflow-y-auto py-1">
      {words.map(({ heard, written }) => (
        <li
          key={heard}
          className="group flex items-center gap-3 px-5 py-2 text-sm hover:bg-wash"
        >
          <span className="min-w-0 flex-1 truncate text-ink-2" title={heard}>
            {heard}
          </span>
          <ArrowRight size={14} className="shrink-0 text-ink-3" />
          <span className="min-w-0 flex-1 truncate font-medium" title={written}>
            {written}
          </span>
          <button
            type="button"
            onClick={() => void commands.removeLearnedWord(heard)}
            aria-label={t("settings.dictionary.remove", { word: written })}
            title={t("settings.dictionary.remove", { word: written })}
            className="grid size-[26px] shrink-0 cursor-pointer place-items-center rounded-md text-ink-3 hover:bg-line hover:text-text focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
          >
            <X size={14} />
          </button>
        </li>
      ))}
    </ul>
  );
};

export const DictionarySettings: React.FC = () => {
  const { t } = useTranslation();
  const words = useLearnedWords();
  const osType = useOsType();

  return (
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <SettingsGroup
        title={t("settings.dictionary.learned.title")}
        description={t("settings.dictionary.learned.description")}
      >
        {osType === "windows" && <LearnToggle />}
        <AddWord />
        <LearnedList words={words} />
      </SettingsGroup>
      <SettingsGroup title={t("settings.dictionary.vocabulary")}>
        <CustomWords descriptionMode="tooltip" grouped />
      </SettingsGroup>
    </div>
  );
};

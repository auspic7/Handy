import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";

interface LiveTextAllModelsProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

export const LiveTextAllModels: React.FC<LiveTextAllModelsProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();

    const enabled = getSetting("live_text_all_models") ?? false;

    return (
      <ToggleSwitch
        checked={enabled}
        onChange={(enabled) => updateSetting("live_text_all_models", enabled)}
        isUpdating={isUpdating("live_text_all_models")}
        label={t("settings.advanced.liveTextAllModels.label")}
        description={t("settings.advanced.liveTextAllModels.description")}
        descriptionMode={descriptionMode}
        grouped={grouped}
      />
    );
  },
);

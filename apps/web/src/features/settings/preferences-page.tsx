import { Select } from "@/components/tracklet/form";
import { List, Section, Setting } from "@/components/tracklet/page";
import { setTheme, type ThemeChoice, useTheme } from "@/features/theme/theme";
import { t } from "@/i18n";
import { SettingsPage } from "./settings-page";

export function PreferencesPage() {
  const theme = useTheme();
  return (
    <SettingsPage title={t("settings.preferences")} description={t("preferences.description")}>
      <Section title={t("preferences.interface")}>
        <List empty="">
          {[
            <Setting
              key="theme"
              title={t("theme.label")}
              description={t("preferences.theme.description")}
            >
              <Select
                aria-label={t("theme.label")}
                value={theme}
                onChange={(e) => setTheme(e.target.value as ThemeChoice)}
              >
                <option value="dark">{t("theme.dark")}</option>
                <option value="light">{t("theme.light")}</option>
                <option value="system">{t("theme.system")}</option>
              </Select>
            </Setting>,
          ]}
        </List>
      </Section>
    </SettingsPage>
  );
}

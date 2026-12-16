import { List, Section, Setting } from "@/components/tracklet/page";
import { Segmented } from "@/components/tracklet/segmented";
import { Switch } from "@/components/ui/switch";
import { setJournalShown, useJournalShown } from "@/features/journal/flag";
import { setReviewShown, useReviewShown } from "@/features/review/flag";
import { setTheme, type ThemeChoice, useTheme } from "@/features/theme/theme";
import { t } from "@/i18n";
import { SettingsPage } from "./settings-page";

export function PreferencesPage() {
  const theme = useTheme();
  const journal = useJournalShown();
  const review = useReviewShown();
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
              <Segmented
                label={t("theme.label")}
                value={theme}
                options={[
                  { value: "system", label: t("theme.system") },
                  { value: "light", label: t("theme.light") },
                  { value: "dark", label: t("theme.dark") },
                ]}
                onChange={(choice: ThemeChoice) => setTheme(choice)}
              />
            </Setting>,
            <Setting key="journal" title={t("journal.title")} description={t("journal.preference")}>
              <Switch
                aria-label={t("journal.title")}
                checked={journal}
                onCheckedChange={setJournalShown}
              />
            </Setting>,
            <Setting key="review" title={t("review.title")} description={t("review.preference")}>
              <Switch
                aria-label={t("review.title")}
                checked={review}
                onCheckedChange={setReviewShown}
              />
            </Setting>,
          ]}
        </List>
      </Section>
    </SettingsPage>
  );
}

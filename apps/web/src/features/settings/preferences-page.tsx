import { Select } from "@/components/tracklet/form";
import { List, Section, Setting } from "@/components/tracklet/page";
import { setTheme, type ThemeChoice, useTheme } from "@/features/theme/theme";
import { SettingsPage } from "./settings-page";

export function PreferencesPage() {
  const theme = useTheme();
  return (
    <SettingsPage title="Preferences" description="How Tracklet looks in this browser.">
      <Section title="Interface">
        <List empty="">
          {[
            <Setting key="theme" title="Theme" description="Follow the system, or choose one.">
              <Select
                aria-label="Theme"
                value={theme}
                onChange={(e) => setTheme(e.target.value as ThemeChoice)}
              >
                <option value="dark">Dark</option>
                <option value="light">Light</option>
                <option value="system">System</option>
              </Select>
            </Setting>,
          ]}
        </List>
      </Section>
    </SettingsPage>
  );
}

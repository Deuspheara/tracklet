/** The workspace roles as shown, in the order of their stored values. */
import { t } from "@/i18n";
import { ROLES } from "@/lib/roles";

const NAMES: Record<(typeof ROLES)[number], string> = {
  Guest: t("admin.role.guest"),
  Member: t("role.member"),
  Admin: t("role.admin"),
  Owner: t("role.owner"),
};

export const ROLE_NAMES = ROLES.map((role) => NAMES[role]);

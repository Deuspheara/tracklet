/**
 * The two kinds of row that carry a choice of looks. The server derives their ids from the person
 * or the project, so a write names no id.
 */
import type { Write } from "@/api/generated";
import type { AvatarChoice, ProjectIconName } from "@/lib/avatar";

export const putAvatar = (userId: string, choice: AvatarChoice): Write => ({
  action: "put",
  model: "user_avatar",
  fields: { user_id: userId, character: choice.character, face: choice.face },
});

export const putProjectIcon = (projectId: string, icon: ProjectIconName): Write => ({
  action: "put",
  model: "project_icon",
  fields: { project_id: projectId, icon },
});

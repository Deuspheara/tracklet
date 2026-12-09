/**
 * The two kinds of row that carry a choice of looks. The server derives their ids from the person
 * or the project, so a write names no id.
 */
import { put } from "@/api/records";
import type { AvatarChoice, ProjectIconName } from "@/lib/avatar";

export const putAvatar = (userId: string, choice: AvatarChoice) =>
  put("user_avatar", { user_id: userId, character: choice.character, face: choice.face });

export const putProjectIcon = (projectId: string, icon: ProjectIconName) =>
  put("project_icon", { project_id: projectId, icon });

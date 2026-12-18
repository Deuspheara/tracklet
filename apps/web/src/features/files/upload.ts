/**
 * Attaching a file to an issue: ask for an upload address, send the bytes there, then record the
 * attachment, as the desktop does.
 */
import { useMutation } from "@tanstack/react-query";
import { toast } from "sonner";
import { z } from "zod";
import { core } from "@/api/core";
import { ApiError, errorMessage, errorStatus } from "@/api/errors";
import { insert, useWrite } from "@/api/records";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { contentType } from "./types";

export interface Uploaded {
  id: string;
  filename: string;
  contentType: string;
}

/** `billing::STORAGE_FULL` on the server. */
const STORAGE_FULL = "your storage is full";

const presigned = z.object({ url: z.string(), s3_key: z.string() });

/** What to say of a file the server did not take. */
export function refused(name: string, error: unknown): string {
  // 413 is also a file over the size limit, which the server words itself.
  if (errorStatus(error) === 413 && errorMessage(error) === STORAGE_FULL)
    return t("billing.storageFull", { name });
  return t("chrome.upload.notAttached", { name, why: errorMessage(error) });
}

/** `issueId` is where files go unless `upload` is told another, as for an issue just created. */
export function useUpload(issueId = "") {
  const { id: ws } = useWorkspace();
  const { write } = useWrite();

  const one = async (file: File, issue_id: string): Promise<Uploaded> => {
    const content_type = contentType(file);
    const about = { issue_id, filename: file.name || "file", size: file.size };
    const slot = await core("POST", "/attachments/presign", presigned, {
      workspace: ws,
      content_type,
      ...about,
    });
    // The address names the server's public origin; the app is served from it.
    const { pathname, search } = new URL(slot.url);
    const sent = await fetch(pathname + search, {
      method: "PUT",
      headers: { "content-type": content_type },
      body: file,
    });
    // The server counts the bytes again as they arrive, and can refuse them then.
    if (sent.status === 413) throw ApiError.from(await sent.json().catch(() => null), 413);
    if (!sent.ok) throw new Error(t("chrome.upload.notArrived"));
    const [id = ""] = await write(
      insert("attachment", { ...about, content_type, s3_key: slot.s3_key }),
    );
    return { id, filename: about.filename, contentType: content_type };
  };

  const mutation = useMutation({
    mutationFn: async ({ files, to }: { files: File[]; to: string }) => {
      const done: Uploaded[] = [];
      // One at a time, so that one refused file does not hide the others.
      for (const file of files) {
        try {
          done.push(await one(file, to));
        } catch (error) {
          toast.error(refused(file.name, error));
        }
      }
      return done;
    },
  });

  return {
    upload: (files: File[], to = issueId) => mutation.mutateAsync({ files, to }),
    uploading: mutation.isPending,
  };
}

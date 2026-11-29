/**
 * Attaching a file to an issue: ask for an upload address, send the bytes there, then record the
 * attachment, as the desktop does.
 */
import { useMutation } from "@tanstack/react-query";
import { toast } from "sonner";
import { z } from "zod";
import { core } from "@/api/core";
import { errorMessage } from "@/api/errors";
import { insert, useWrite } from "@/api/records";
import { useWorkspace } from "@/features/workspace/context";
import { contentType } from "./types";

export interface Uploaded {
  id: string;
  filename: string;
  contentType: string;
}

const presigned = z.object({ url: z.string(), s3_key: z.string() });

export function useUpload(issueId: string) {
  const { id: ws } = useWorkspace();
  const { write } = useWrite();

  const one = async (file: File): Promise<Uploaded> => {
    const content_type = contentType(file);
    const about = { issue_id: issueId, filename: file.name || "file", size: file.size };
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
    if (!sent.ok) throw new Error("the file did not arrive");
    const [id = ""] = await write(
      insert("attachment", { ...about, content_type, s3_key: slot.s3_key }),
    );
    return { id, filename: about.filename, contentType: content_type };
  };

  const mutation = useMutation({
    mutationFn: async (files: File[]) => {
      const done: Uploaded[] = [];
      // One at a time, so that one refused file does not hide the others.
      for (const file of files) {
        try {
          done.push(await one(file));
        } catch (error) {
          toast.error(`${file.name} was not attached: ${errorMessage(error)}`);
        }
      }
      return done;
    },
  });

  return { upload: mutation.mutateAsync, uploading: mutation.isPending };
}

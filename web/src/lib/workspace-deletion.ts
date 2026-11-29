import { cachedWorkspace, forgetWorkspace } from "./workspace-cache";
import { clearOutbox } from "./workspace-outbox";

const channelName = "tackle:workspace-deleted";

/**
 * Remove every browser copy of a permanently deleted workspace for this
 * account: issue drafts, this tab's queued changes, the cached snapshot, and
 * the remembered selection. Other tabs clear their own queues on the broadcast.
 */
export function purgeDeletedWorkspace(username: string, id: string) {
  try {
    for (const key of Object.keys(localStorage))
      if (key.startsWith(`tackle:draft:${username}:${id}:`))
        localStorage.removeItem(key);
    if (localStorage.getItem(`tackle:workspace:${username}`) === id)
      localStorage.removeItem(`tackle:workspace:${username}`);
  } catch {
    /* Storage may be unavailable; listing also purges unavailable drafts. */
  }
  try {
    clearOutbox(username, id);
  } catch {
    /* Tab storage may be unavailable. */
  }
  if (cachedWorkspace(username, id)) forgetWorkspace();
}

export function announceWorkspaceDeletion(username: string, id: string) {
  try {
    const channel = new BroadcastChannel(channelName);
    channel.postMessage({ username, id });
    channel.close();
  } catch {
    /* Other tabs still lose access on their next revalidation. */
  }
}

export function onWorkspaceDeleted(
  listener: (username: string, id: string) => void,
) {
  let channel: BroadcastChannel;
  try {
    channel = new BroadcastChannel(channelName);
  } catch {
    return () => {};
  }
  channel.onmessage = ({ data }) => {
    if (typeof data?.username === "string" && typeof data?.id === "string")
      listener(data.username, data.id);
  };
  return () => channel.close();
}

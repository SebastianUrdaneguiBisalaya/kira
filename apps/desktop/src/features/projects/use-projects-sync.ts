import { useRouter } from "@tanstack/react-router";
import { useEffect } from "react";

import { useSessions } from "../sessions/store";
import { useSidebar } from "../sidebar/store";
import { findPictures } from "./pictures";
import { useProjects } from "./store";

/**
 * Keeps `useProjects` in step with the app and the disk, and drops the sidebar's filter when its
 * project is gone. Also looks for the pictures of the new ones. Mount it once.
 */
export function useProjectsSync() {
  const router = useRouter();

  useEffect(() => {
    const load = () => void useProjects.getState().load();
    load();
    // Nothing tells when a folder is deleted outside Kira: look again on each page and return.
    window.addEventListener("focus", load);
    const stopRouter = router.subscribe("onResolved", ({ pathChanged }) => {
      if (pathChanged) {
        load();
      }
    });
    const stopSessions = useSessions.subscribe((state, previous) => {
      if (state.version !== previous.version) {
        load();
      }
    });
    const stopProjects = useProjects.subscribe(({ available }) => {
      findPictures(available);
      const { project, setProject } = useSidebar.getState();
      if (project && !available.some((item) => item.id === project)) {
        setProject(null);
      }
    });
    return () => {
      window.removeEventListener("focus", load);
      stopRouter();
      stopSessions();
      stopProjects();
    };
  }, [router]);
}

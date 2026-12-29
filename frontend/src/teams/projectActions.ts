import { createContext } from "react";

/** Báo cho App biết Dự án cục bộ vừa đổi, hoặc mở Dự án đó ở khung chat. */
export interface ProjectActions { linked: () => void; open: (workspaceId: string, plan: boolean) => void }

export const ProjectActionsContext = createContext<ProjectActions>({ linked: () => {}, open: () => {} });

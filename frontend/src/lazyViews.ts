// Các view nặng, chỉ tải khi mở.
import { lazy } from "react";

export const OverviewHost = lazy(() => import("./overview").then((m) => ({ default: m.OverviewHost })));
export const AdminView = lazy(() => import("./admin/AdminView").then((m) => ({ default: m.AdminView })));
export const TeamsView = lazy(() => import("./teams/TeamsView").then((m) => ({ default: m.TeamsView })));
export const SchedulesPage = lazy(() => import("./overview/schedules/SchedulesPage").then((m) => ({ default: m.SchedulesPage })));

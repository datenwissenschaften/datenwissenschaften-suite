// The renderer's only door to the system: Tauri commands implemented in src-tauri/src.

import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';

const win = getCurrentWindow();

export const api = {
  overview: () => invoke('overview'),
  setTheme: (theme) => invoke('theme_set', { theme }),
  setCompany: (company) => invoke('company_set', { company }),
  saveCustomer: (customer) => invoke('customer_save', { customer }),
  saveProject: (project) => invoke('project_save', { project }),
  deleteCustomer: (id) => invoke('customer_delete', { id }),
  deleteProject: (id) => invoke('project_delete', { id }),

  day: (date) => invoke('day_get', { date }),
  /** key: { date, projectId, task }; hours as typed, blank or 0 removes the entry. */
  setEntry: (key, hours, replacing = null) => invoke('entry_set', { key, hours, replacing }),
  suggestTasks: (projectId, typed) => invoke('tasks_suggest', { projectId, typed }),
  week: (date, added) => invoke('week_get', { date, added }),
  month: (month) => invoke('month_get', { month }),
  makeReport: (projectId, month) => invoke('report_make', { projectId, month }),

  pickImage: () => invoke('pick_image'),
  pickFolder: () => invoke('pick_folder'),
  openDataFile: () => invoke('data_file_open'),
  moveDataFile: () => invoke('data_file_move'),

  show: () => win.show(),
  minimize: () => win.minimize(),
  toggleMaximize: () => win.toggleMaximize(),
  isMaximized: () => win.isMaximized(),
  onResized: (fn) => win.onResized(fn),
  close: () => win.close(),
};

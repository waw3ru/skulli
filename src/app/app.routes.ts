import { Routes } from '@angular/router';
import { authGuard } from './core/auth.guard';

export const routes: Routes = [
  {
    path: 'login',
    loadComponent: () =>
      import('./features/login/login.component').then((m) => m.LoginComponent),
  },
  {
    path: '',
    canActivate: [authGuard],
    loadComponent: () =>
      import('./layout/app-shell.component').then((m) => m.AppShellComponent),
    children: [
      { path: '', redirectTo: 'today', pathMatch: 'full' },
      {
        path: 'today',
        loadComponent: () =>
          import('./features/today/today.component').then((m) => m.TodayComponent),
      },
      {
        path: 'attendance',
        loadComponent: () =>
          import('./features/attendance/attendance.component').then((m) => m.AttendanceComponent),
      },
      {
        path: 'gradebook',
        loadComponent: () =>
          import('./features/gradebook/gradebook.component').then((m) => m.GradebookComponent),
      },
      {
        path: 'reports',
        loadComponent: () =>
          import('./features/reports/reports.component').then((m) => m.ReportCardsComponent),
      },
      {
        path: 'fees',
        loadComponent: () =>
          import('./features/fees/fees.component').then((m) => m.FeesComponent),
      },
      {
        path: 'dashboard',
        loadComponent: () =>
          import('./features/dashboard/dashboard.component').then((m) => m.DashboardComponent),
      },
      {
        path: 'communications',
        loadComponent: () =>
          import('./features/communications/communications.component').then(
            (m) => m.CommunicationsComponent
          ),
      },
      {
        path: 'learners',
        loadComponent: () =>
          import('./features/learners/learners.component').then((m) => m.LearnersComponent),
      },
      {
        path: 'classes',
        loadComponent: () =>
          import('./features/classes/classes.component').then((m) => m.ClassesComponent),
      },
      {
        path: 'teachers',
        loadComponent: () =>
          import('./features/teachers/teachers.component').then((m) => m.TeachersComponent),
      },
      {
        path: 'calendar',
        loadComponent: () =>
          import('./features/calendar/calendar.component').then((m) => m.CalendarComponent),
      },
      {
        path: 'settings',
        loadComponent: () =>
          import('./features/settings/settings.component').then((m) => m.SettingsComponent),
      },
      {
        path: 'operations',
        loadComponent: () =>
          import('./features/operations/operations.component').then((m) => m.OperationsComponent),
      },
      {
        path: 'import',
        loadComponent: () =>
          import('./features/import/import.component').then((m) => m.ImportComponent),
      },
    ],
  },
  { path: '**', redirectTo: '' },
];

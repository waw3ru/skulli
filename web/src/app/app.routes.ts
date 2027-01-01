import {inject} from '@angular/core';
import {CanMatchFn, Router, Routes} from '@angular/router';
import {LoginComponent} from './features/auth/login/login.component';
import {SettingsComponent} from './features/settings/settings.component';
import {ImportComponent} from './features/import/import.component';
import {LearnersComponent} from './features/learners/learners.component';
import {ClassesComponent} from './features/classes/classes.component';
import {TeachersComponent} from './features/teachers/teachers.component';
import {CalendarComponent} from './features/calendar/calendar.component';
import {AttendanceComponent} from './features/attendance/attendance.component';
import {TodayComponent} from './features/today/today.component';
import {GradebookComponent} from './features/gradebook/gradebook.component';
import {ReportCardsComponent} from './features/report-cards/report-cards.component';
import {FeesReceiptsComponent} from './features/fees-receipts/fees-receipts.component';
import {DashboardComponent} from './features/dashboard/dashboard.component';
import {CommunicationsComponent} from './features/communications/communications.component';
import {AuditLogComponent} from './features/audit-log/audit-log.component';
import {BackupRestoreComponent} from './features/backup-restore/backup-restore.component';
import {YearEndComponent} from './features/year-end/year-end.component';
import {AuthService} from './core/services/auth.service';

const authGuard: CanMatchFn = () => {
  const auth = inject(AuthService);
  const router = inject(Router);
  if (auth.isLoggedIn) return true;
  return router.createUrlTree(['/login']);
};

const guestGuard: CanMatchFn = () => {
  const auth = inject(AuthService);
  const router = inject(Router);
  if (!auth.isLoggedIn) return true;
  return router.createUrlTree(['/today']);
};

export const routes: Routes = [
  { path: 'login', component: LoginComponent, canMatch: [guestGuard] },
  { path: '', redirectTo: '/today', pathMatch: 'full' },
  {
    path: '',
    canMatch: [authGuard],
    children: [
      { path: 'today', component: TodayComponent, data: { title: 'Today' } },
      { path: 'dashboard', component: DashboardComponent, data: { title: 'Dashboard' } },
      { path: 'learners', component: LearnersComponent, data: { title: 'Learners' } },
      { path: 'classes', component: ClassesComponent, data: { title: 'Classes' } },
      { path: 'teachers', component: TeachersComponent, data: { title: 'Teachers' } },
      { path: 'attendance', component: AttendanceComponent, data: { title: 'Attendance' } },
      { path: 'gradebook', component: GradebookComponent, data: { title: 'Gradebook' } },
      { path: 'report-cards', component: ReportCardsComponent, data: { title: 'Report Cards' } },
      { path: 'fees-receipts', component: FeesReceiptsComponent, data: { title: 'Fees & Receipts' } },
      { path: 'calendar', component: CalendarComponent, data: { title: 'Calendar' } },
      { path: 'communications', component: CommunicationsComponent, data: { title: 'Communications' } },
      { path: 'audit-log', component: AuditLogComponent, data: { title: 'Audit Log' } },
      { path: 'backup-restore', component: BackupRestoreComponent, data: { title: 'Backup & Restore' } },
      { path: 'year-end', component: YearEndComponent, data: { title: 'Year-End Wizard' } },
      { path: 'settings', component: SettingsComponent, data: { title: 'Settings' } },
      { path: 'import', component: ImportComponent, data: { title: 'Import' } },
    ],
  },
  { path: '**', redirectTo: '/login' },
];

import {inject} from '@angular/core';
import {CanMatchFn, Router, Routes} from '@angular/router';
import {LoginComponent} from './features/auth/login/login.component';
import {SettingsComponent} from './features/settings/settings.component';
import {ImportComponent} from './features/import/import.component';
import {LearnersComponent} from './features/learners/learners.component';
import {ClassesComponent} from './features/classes/classes.component';
import {TeachersComponent} from './features/teachers/teachers.component';
import {CalendarComponent} from './features/calendar/calendar.component';
import {NotImplementedComponent} from './shared/not-implemented/not-implemented.component';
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
      { path: 'today', component: NotImplementedComponent, data: { title: 'Today' } },
      { path: 'dashboard', component: NotImplementedComponent, data: { title: 'Dashboard' } },
      { path: 'learners', component: LearnersComponent, data: { title: 'Learners' } },
      { path: 'classes', component: ClassesComponent, data: { title: 'Classes' } },
      { path: 'teachers', component: TeachersComponent, data: { title: 'Teachers' } },
      { path: 'attendance', component: NotImplementedComponent, data: { title: 'Attendance' } },
      { path: 'gradebook', component: NotImplementedComponent, data: { title: 'Gradebook' } },
      { path: 'report-cards', component: NotImplementedComponent, data: { title: 'Report Cards' } },
      { path: 'fees-receipts', component: NotImplementedComponent, data: { title: 'Fees & Receipts' } },
      { path: 'calendar', component: CalendarComponent, data: { title: 'Calendar' } },
      { path: 'communications', component: NotImplementedComponent, data: { title: 'Communications' } },
      { path: 'settings', component: SettingsComponent, data: { title: 'Settings' } },
      { path: 'import', component: ImportComponent, data: { title: 'Import' } },
    ],
  },
  { path: '**', redirectTo: '/login' },
];

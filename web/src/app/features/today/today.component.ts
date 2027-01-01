import {Component, OnInit} from '@angular/core';
import {NgFor, NgIf} from '@angular/common';
import {RouterLink} from '@angular/router';
import {ApiService} from '../../core/services/api.service';
import {AtRiskLearner, HolidayDto, KeyDateDto, TodayClassCard, TodayResponse, TodayStats} from '../../core/models';

@Component({
  selector: 'app-today',
  standalone: true,
  imports: [NgFor, NgIf, RouterLink],
  template: `
    <div class="page">
      <div class="page-header">
        <h1>Today</h1>
        <div class="meta">{{ today }} &bull; {{ term }} &bull; Week {{ week }}</div>
      </div>

      <div class="kpi">
        <div class="kpi-card">
          <div class="kpi-value">{{ stats.registers_taken }} / {{ stats.registers_expected }}</div>
          <div class="kpi-label">Registers taken today</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-value">{{ stats.present_today }} / {{ stats.enrolled_today }}</div>
          <div class="kpi-label">Present / enrolled today</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-value" [class.atrisk]="stats.at_risk > 0">{{ stats.at_risk }}</div>
          <div class="kpi-label">At risk</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-value">{{ stats.watch_list }}</div>
          <div class="kpi-label">Watch list</div>
        </div>
      </div>

      <div class="card">
        <h2>Class registers</h2>
        <table class="table">
          <thead>
            <tr><th>Class</th><th>Grade</th><th>Teacher</th><th>Status</th><th>Present</th><th>Term att.</th><th></th></tr>
          </thead>
          <tbody>
            <tr *ngFor="let c of classes">
              <td>{{ c.label }}</td><td>{{ c.grade_name }}</td><td>{{ c.teacher_name || '—' }}</td>
              <td><span class="pill" [class.ok]="c.taken">{{ c.taken ? 'Taken' : 'Not taken' }}</span></td>
              <td>{{ c.present_today }} / {{ c.enrolled_today }}</td>
              <td>{{ c.term_attendance != null ? (c.term_attendance*100).toFixed(0)+'%' : '—' }}</td>
              <td><button class="btn small" [routerLink]="['/attendance']">Open</button></td>
            </tr>
          </tbody>
        </table>
      </div>

      <div class="card atrisk" *ngIf="at_risk.length">
        <h2>At-risk learners</h2>
        <table class="table">
          <thead><tr><th>Learner</th><th>Class</th><th>Flags</th><th>Attendance</th></tr></thead>
          <tbody>
            <tr *ngFor="let a of at_risk">
              <td>{{ a.first_name }} {{ a.last_name }}</td><td>{{ a.class_label }}</td>
              <td>{{ a.flags }}</td><td>{{ a.attendance != null ? (a.attendance*100).toFixed(0)+'%' : '—' }}</td>
            </tr>
          </tbody>
        </table>
      </div>

      <div class="card" *ngIf="key_dates.length">
        <h2>Next key dates</h2>
        <table class="table">
          <thead><tr><th>Title</th><th>Date</th><th>Kind</th></tr></thead>
          <tbody>
            <tr *ngFor="let k of key_dates">
              <td>{{ k.title }}</td><td>{{ k.date }}</td><td>{{ k.kind }}</td>
            </tr>
          </tbody>
        </table>
      </div>

      <div class="card" *ngIf="holidays.length">
        <h2>Holidays</h2>
        <table class="table">
          <thead><tr><th>Date</th><th>Name</th><th>Type</th></tr></thead>
          <tbody>
            <tr *ngFor="let h of holidays">
              <td>{{ h.date }}</td><td>{{ h.name }}</td><td>{{ h.ty }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>
  `,
  styles: [`
    :host { display: block; font-family: system-ui, Segoe UI, sans-serif; color: #2b1b2a; }
    .page-header { display: flex; justify-content: space-between; align-items: baseline; margin-bottom: 14px; }
    h1 { font-size: 1.6rem; margin: 0; color: #6b2a4a; }
    .meta { font-size: 0.85rem; color: #6b5b63; }
    .kpi { display: flex; gap: 14px; margin-bottom: 14px; }
    .kpi-card { background: #fff; border: 1px solid #e8dede; border-radius: 10px; padding: 14px; flex: 1; min-width: 150px; }
    .kpi-value { font-size: 1.75rem; font-weight: 800; color: #6b2a4a; }
    .kpi-value.atrisk { color: #b00020; }
    .kpi-label { font-size: 0.8rem; color: #6b5b63; margin-top: 4px; }
    .card { background: #fff; padding: 16px; border-radius: 10px; border: 1px solid #e8dede; margin-bottom: 14px; }
    h2 { font-size: 1.1rem; margin: 0 0 8px 0; color: #6b2a4a; border-bottom: 2px solid #e07a5f; padding-bottom: 4px; }
    .table { width: 100%; border-collapse: collapse; font-size: 0.9rem; margin-top: 8px; }
    th { text-align: left; color: #6b5b63; padding: 8px; border-bottom: 1px solid #e8dede; }
    td { padding: 8px; border-bottom: 1px solid #f0ebeC; }
    .pill { padding: 2px 10px; border-radius: 12px; font-size: 0.8rem; font-weight: 700; border: 1px solid #d8ced3; }
    .pill.ok { background: #e3f2e3; color: #1e7a34; border-color: #1e7a34; }
    .btn { padding: 6px 12px; background: #e07a5f; border: none; color: #fff; border-radius: 6px; font-weight: 700; cursor: pointer; font-size: 0.85rem; }
    .btn.small { padding: 4px 8px; font-size: 0.8rem; }
    .btn:hover { filter: brightness(0.95); }
  `],
})
export class TodayComponent implements OnInit {
  today = '';
  term = '';
  week = '';
  stats: TodayStats = { registers_taken: 0, registers_expected: 0, present_today: 0, enrolled_today: 0, at_risk: 0, watch_list: 0 };
  classes: TodayClassCard[] = [];
  at_risk: AtRiskLearner[] = [];
  key_dates: KeyDateDto[] = [];
  holidays: HolidayDto[] = [];

  constructor(private api: ApiService) {}

  async ngOnInit() {
    const t: TodayResponse = await this.api.today();
    this.today = t.today;
    this.term = t.term ?? '—';
    this.stats = t.stats;
    this.classes = t.classes;
    this.at_risk = t.at_risk;
    this.key_dates = t.key_dates;
    this.holidays = t.holidays;
    this.week = this.weekOf(t.today);
  }

  weekOf(date: string): string {
    const d = new Date(date + 'T00:00:00');
    const start = new Date(d.getFullYear(), 0, 1);
    const diff = d.getTime() - start.getTime();
    const oneWeek = 1000 * 60 * 60 * 24 * 7;
    return Math.ceil((diff + oneWeek) / oneWeek).toString();
  }
}

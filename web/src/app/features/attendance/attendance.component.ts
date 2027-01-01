import {Component, OnInit} from '@angular/core';
import {FormsModule} from '@angular/forms';
import {NgFor, NgIf} from '@angular/common';
import {ApiService} from '../../core/services/api.service';
import {AttendanceMarkDto, ClassDto, RegisterDto, SaveMarkRequest, SchoolDayInfo} from '../../core/models';
import {AuthService} from '../../core/services/auth.service';

const MARKS: ('A' | 'L' | 'E')[] = ['A', 'L', 'E'];

@Component({
  selector: 'app-attendance',
  standalone: true,
  imports: [FormsModule, NgFor, NgIf],
  template: `
    <div class="page">
      <div class="page-header">
        <h1>Attendance</h1>
      </div>

      <div class="card controls">
        <div class="field" style="width:220px; display:inline-block; margin-right:12px;">
          <label>Class</label>
          <select [(ngModel)]="classId" (change)="loadRegisters()">
            <option value="">-- class --</option>
            <option *ngFor="let c of classes" [value]="c.id">{{ c.label }} ({{ c.grade_name }}{{ c.stream ? c.stream : '' }})</option>
          </select>
        </div>
        <div class="field" style="width:140px; display:inline-block; margin-right:12px;">
          <label>Date</label>
          <input type="date" [(ngModel)]="date" (change)="onDateChange()" />
        </div>
        <div class="field" style="display:inline-block; margin-right:12px; align-self:end;">
          <button class="btn" (click)="prevDay()">Prev day</button>
          <button class="btn" (click)="nextDay()">Next day</button>
        </div>
        <div class="meta" *ngIf="schoolInfo">
          <span class="pill" [class.ok]="schoolInfo.is_school_day">{{ schoolInfo.is_school_day ? 'School day' : 'Not a school day' }}</span>
          <span *ngIf="schoolInfo.prev_school_day">Prev: {{ schoolInfo.prev_school_day }}</span>
          <span *ngIf="schoolInfo.next_school_day">Next: {{ schoolInfo.next_school_day }}</span>
        </div>
        <div class="error" *ngIf="err">{{ err }}</div>
      </div>

      <div class="register-info" *ngIf="register">
        <div><b>Register {{ register.id }}:</b> taken {{ register.date }} by {{ register.taken_by }}</div>
        <div>Present: {{ register.present_count }} / Enrolled: {{ register.enrolled_count }}</div>
      </div>

      <div class="card" *ngIf="register">
        <div class="marks-grid">
          <div class="mark-header">
            <div class="learner-cell">Learner</div>
            <div class="mark-cell" *ngFor="let m of MARKS">{{ m }}</div>
            <div class="note-cell">Note</div>
          </div>
          <div class="mark-row" *ngFor="let mark of marks; trackBy: trackById">
            <div class="learner-cell">{{ mark.learner_name }}</div>
            <div class="mark-cell" *ngFor="let m of MARKS">
              <button class="mk" [class.active]="mark.mark === m" (click)="setMark(mark, m)">{{ m }}</button>
            </div>
            <div class="note-cell">
              <input [(ngModel)]="mark.note" placeholder="note" />
            </div>
          </div>
        </div>
        <div class="termpct" *ngIf="termPct != null">Class term attendance: {{ (termPct*100).toFixed(0) }}%</div>
      </div>

      <div class="card" *ngIf="lastRegisters.length">
        <h3>Last 5 registers</h3>
        <table class="table">
          <thead><tr><th>Date</th><th>Present</th><th>Enrolled</th><th>Taken by</th></tr></thead>
          <tbody>
            <tr *ngFor="let r of lastRegisters">
              <td>{{ r.date }}</td><td>{{ r.present_count }}</td><td>{{ r.enrolled_count }}</td><td>{{ r.taken_by }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>
  `,
  styles: [`
    :host { display: block; font-family: system-ui, Segoe UI, sans-serif; color: #2b1b2a; }
    .page-header { margin-bottom: 14px; }
    h1 { font-size: 1.6rem; margin: 0; color: #6b2a4a; }
    .card { background: #fff; padding: 16px; border-radius: 10px; border: 1px solid #e8dede; margin-bottom: 14px; }
    .controls { display: flex; gap: 14px; align-items: start; flex-wrap: wrap; }
    .field { margin-bottom: 10px; display: flex; flex-direction: column; gap: 6px; }
    label { font-size: 0.85rem; font-weight: 700; color: #6b5b63; }
    select, input { padding: 8px 10px; border: 1px solid #d8ced3; border-radius: 6px; font-size: 0.95rem; }
    .btn { padding: 8px 14px; background: #e07a5f; border: none; color: #fff; border-radius: 6px; font-weight: 700; cursor: pointer; font-size: 0.9rem; }
    .btn:hover { filter: brightness(0.95); }
    .meta { margin-left: auto; display: flex; gap: 12px; align-items: center; font-size: 0.85rem; color: #6b5b63; }
    .pill { padding: 2px 10px; border-radius: 12px; font-size: 0.8rem; font-weight: 700; border: 1px solid #d8ced3; }
    .pill.ok { background: #e3f2e3; color: #1e7a34; border-color: #1e7a34; }
    .error { color: #b00020; margin-top: 8px; font-size: 0.85rem; }
    .register-info { margin-bottom: 10px; font-size: 0.9rem; color: #6b5b63; }
    .marks-grid { max-width: 700px; }
    .mark-header { display: flex; gap: 6px; border-bottom: 2px solid #6b2a4a; padding-bottom: 4px; font-weight: 700; font-size: 0.85rem; color: #6b5b63; }
    .mark-row { display: flex; gap: 6px; align-items: center; padding: 6px 0; border-bottom: 1px solid #f0ebeC; }
    .learner-cell { flex: 1; min-width: 150px; }
    .mark-cell { flex: 0 0 44px; display: flex; justify-content: center; }
    .note-cell { flex: 1; }
    .mk { width: 34px; height: 34px; border: 1px solid #d8ced3; border-radius: 6px; background: #fff; cursor: pointer; font-weight: 700; }
    .mk.active { background: #e07a5f; color: #fff; border-color: #e07a5f; }
    .mk:hover { border-color: #c95f3c; }
    input { width: 100%; box-sizing: border-box; }
    .table { width: 100%; border-collapse: collapse; font-size: 0.9rem; margin-top: 8px; }
    th { text-align: left; color: #6b5b63; padding: 8px; border-bottom: 1px solid #e8dede; }
    td { padding: 8px; border-bottom: 1px solid #f0ebeC; }
    .termpct { margin-top: 10px; font-weight: 700; color: #6b2a4a; }
  `],
})
export class AttendanceComponent implements OnInit {
  classes: ClassDto[] = [];
  classId: number | null = null;
  date = '';
  marks: AttendanceMarkDto[] = [];
  register: RegisterDto | null = null;
  lastRegisters: RegisterDto[] = [];
  termPct: number | null = null;
  schoolInfo: SchoolDayInfo | null = null;
  err = '';
  saving = false;
  readonly MARKS = MARKS;

  constructor(private api: ApiService, public auth: AuthService) {}

  async ngOnInit() {
    this.classes = await this.api.listClasses();
    const t = await this.api.getToday();
    this.date = t.today;
    await this.onDateChange();
  }

  async onDateChange() {
    this.err = '';
    if (!this.date) return;
    await this.loadRegisters();
    await this.loadLastRegisters();
    this.schoolInfo = await this.api.schoolDayInfo(this.date).catch(() => null);
  }

  async loadRegisters() {
    if (!this.classId || !this.date) return;
    const regs = await this.api.listRegisters(this.classId, this.date, this.date);
    this.register = regs[0] || null;
    if (this.register) {
      this.marks = await this.api.listAttendanceMarks(this.register.id);
    } else {
      this.marks = [];
    }
    // term pct for the class (mean of learners) - simplified: use today's present/enrolled if register exists
    this.termPct = this.register ? (this.register.present_count / Math.max(1, this.register.enrolled_count)) : null;
  }

  async loadLastRegisters() {
    if (!this.classId) return;
    this.lastRegisters = await this.api.listRegisters(this.classId);
    this.lastRegisters = this.lastRegisters.slice(0, 5);
  }

  async setMark(mark: AttendanceMarkDto, m: 'A' | 'L' | 'E') {
    if (this.saving) return;
    const req: SaveMarkRequest = { register_id: this.register!.id, learner_id: mark.learner_id, mark: m, note: mark.note };
    this.saving = true;
    const res = await this.api.saveMark(req);
    this.saving = false;
    if (res.ok) {
      mark.mark = m;
    } else {
      alert(res.error ?? 'Failed to save mark');
    }
  }

  trackById = (_: number, m: AttendanceMarkDto) => m.id;

  async prevDay() {
    if (!this.schoolInfo?.prev_school_day) return;
    this.date = this.schoolInfo.prev_school_day;
    await this.onDateChange();
  }

  async nextDay() {
    if (!this.schoolInfo?.next_school_day) return;
    this.date = this.schoolInfo.next_school_day;
    await this.onDateChange();
  }
}

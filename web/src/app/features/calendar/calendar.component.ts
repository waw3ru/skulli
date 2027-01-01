import {Component, OnInit} from '@angular/core';
import {FormsModule} from '@angular/forms';
import {NgFor} from '@angular/common';
import {ApiService} from '../../core/services/api.service';
import {
  HolidayDto,
  KeyDateDto,
  TermDto,
  UpsertHolidayRequest,
  UpsertKeyDateRequest,
  UpsertResponse,
  UpsertTermRequest
} from '../../core/models';

@Component({
  selector: 'app-calendar',
  standalone: true,
  imports: [FormsModule, NgFor],
  template: `
    <div class="page">
      <h1>Calendar</h1>

      <div class="card">
        <h2>Terms</h2>
        <table class="table">
          <thead><tr><th>Year</th><th>Term</th><th>Starts</th><th>Ends</th><th>Fees Due</th><th></th></tr></thead>
          <tbody>
            <tr *ngFor="let t of terms">
              <td>{{ t.year_name }}</td><td>{{ t.name }}</td><td>{{ t.start_date }}</td><td>{{ t.end_date }}</td><td>{{ t.fees_due }}</td>
              <td><button class="btn small" (click)="editTerm(t)">Edit</button></td>
            </tr>
          </tbody>
        </table>
        <button class="btn small" style="margin-top:8px;" (click)="editTerm()">+ Add term</button>
      </div>

      <div class="card">
        <h2>Holidays</h2>
        <table class="table">
          <thead><tr><th>Date</th><th>Name</th><th>Type</th><th></th></tr></thead>
          <tbody>
            <tr *ngFor="let h of holidays">
              <td>{{ h.date }}</td><td>{{ h.name }}</td><td>{{ h.ty }}</td>
              <td><button class="btn small" (click)="editHoliday(h)">Edit</button></td>
            </tr>
          </tbody>
        </table>
        <button class="btn small" style="margin-top:8px;" (click)="editHoliday()">+ Add holiday</button>
      </div>

      <div class="card">
        <h2>Key Dates</h2>
        <table class="table">
          <thead><tr><th>Term</th><th>Title</th><th>Date</th><th>Kind</th><th></th></tr></thead>
          <tbody>
            <tr *ngFor="let k of keyDates">
              <td>{{ k.term_name }}</td><td>{{ k.title }}</td><td>{{ k.date }}</td><td>{{ k.kind }}</td>
              <td><button class="btn small" (click)="editKeyDate(k)">Edit</button></td>
            </tr>
          </tbody>
        </table>
        <button class="btn small" style="margin-top:8px;" (click)="editKeyDate()">+ Add key date</button>
      </div>
    </div>
  `,
  styles: [`
    :host { display: block; font-family: system-ui, Segoe UI, sans-serif; color: #2b1b2a; }
    h1 { font-size: 1.6rem; margin: 0 0 14px 0; color: #6b2a4a; }
    h2 { font-size: 1.1rem; margin: 0 0 8px 0; color: #6b2a4a; border-bottom: 2px solid #e07a5f; padding-bottom: 4px; }
    .card { background: #fff; padding: 16px; border-radius: 10px; border: 1px solid #e8dede; margin-bottom: 14px; }
    .table { width: 100%; border-collapse: collapse; font-size: 0.9rem; }
    th { text-align: left; color: #6b5b63; padding: 8px; border-bottom: 1px solid #e8dede; }
    td { padding: 8px; border-bottom: 1px solid #f0ebeC; }
    .btn { padding: 6px 14px; background: #e07a5f; border: none; color: #fff; border-radius: 6px; font-weight: 700; cursor: pointer; font-size: 0.9rem; }
    .btn.small { padding: 4px 10px; font-size: 0.8rem; }
    .btn:hover { filter: brightness(0.95); }
  `],
})
export class CalendarComponent implements OnInit {
  terms: TermDto[] = [];
  holidays: HolidayDto[] = [];
  keyDates: KeyDateDto[] = [];

  constructor(private api: ApiService) {}

  async ngOnInit() {
    [this.terms, this.holidays, this.keyDates] = await Promise.all([
      this.api.listTerms(), this.api.listHolidays(), this.api.listKeyDates(),
    ]);
  }

  async editTerm(t?: TermDto) {
    const yearName = prompt('Academic year name', t ? t.year_name : '2026');
    if (yearName === null) return;
    const name = prompt('Term name', t ? t.name : 'Term 1');
    if (name === null) return;
    const start = prompt('Start date (YYYY-MM-DD)', t ? t.start_date : '');
    if (start === null) return;
    const end = prompt('End date (YYYY-MM-DD)', t ? t.end_date : '');
    if (end === null) return;
    const due = prompt('Fees due date (YYYY-MM-DD)', t ? t.fees_due : '');
    if (due === null) return;
    const req: UpsertTermRequest = {
      id: t?.id, year_id: t?.year_id ?? 1, name, start_date: start, end_date: end, fees_due: due,
    };
    const res: UpsertResponse = await this.api.upsertTerm(req);
    if (res.ok) { this.ngOnInit(); } else { alert(res.error ?? 'Failed'); }
  }

  async editHoliday(h?: HolidayDto) {
    const date = prompt('Date (YYYY-MM-DD)', h ? h.date : '');
    if (date === null) return;
    const name = prompt('Name', h ? h.name : '');
    if (name === null) return;
    const ty = prompt('Type (holiday / school closure)', h ? h.ty : 'holiday');
    if (ty === null) return;
    const req: UpsertHolidayRequest = { id: h?.id, date, name, ty };
    const res: UpsertResponse = await this.api.upsertHoliday(req);
    if (res.ok) { this.ngOnInit(); } else { alert(res.error ?? 'Failed'); }
  }

  async editKeyDate(k?: KeyDateDto) {
    const title = prompt('Title', k ? k.title : '');
    if (title === null) return;
    const date = prompt('Date (YYYY-MM-DD)', k ? k.date : '');
    if (date === null) return;
    const kind = prompt('Kind (event)', k ? k.kind : 'event');
    if (kind === null) return;
    const term = this.terms[0];
    if (!term) { alert('Add a term first'); return; }
    const req: UpsertKeyDateRequest = { id: k?.id, term_id: term.id, title, date, kind };
    const res: UpsertResponse = await this.api.upsertKeyDate(req);
    if (res.ok) { this.ngOnInit(); } else { alert(res.error ?? 'Failed'); }
  }
}

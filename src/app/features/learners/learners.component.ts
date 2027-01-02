import { Component, ElementRef, OnInit, ViewChild, computed, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { ActivatedRoute } from '@angular/router';
import { AppStateService } from '../../core/app-state.service';
import {
  AdminLists,
  ClassListItem,
  LearnerDetail,
  LearnerListItem,
  LearnerTermGlance,
} from '../../core/models';
import { TauriApiService, extractError } from '../../core/tauri-api.service';

type LearnerTab = 'details' | 'payments' | 'plans';
type SortKey = 'name' | 'class_code' | 'attendance_pct' | 'term_average' | 'balance_minor' | 'flags';

@Component({
  selector: 'app-learners',
  standalone: true,
  imports: [FormsModule],
  template: `
    <div class="page">
      <div class="page-head">
        <div>
          <h1>Learners</h1>
          <p class="subtitle">{{ learners().length }} showing · search, edit profile, photo, payments, and term at a glance.</p>
        </div>
        <div class="head-actions">
          <button type="button" class="btn btn-secondary btn-sm" (click)="exportAs('csv')">Export CSV</button>
          <button type="button" class="btn btn-secondary btn-sm" (click)="exportAs('xlsx')">Export XLSX</button>
          @if (canEdit()) {
            <button type="button" class="btn btn-copper btn-sm" (click)="startNew()">+ Add Learner</button>
          }
        </div>
      </div>

      @if (error()) {
        <div class="banner banner-error" role="alert">{{ error() }}</div>
      }
      @if (notice()) {
        <div class="banner banner-success" role="status">{{ notice() }}</div>
      }

      <div class="split-layout">
        <!-- Left pane: Search & list -->
        <section class="card list-pane">
          <search class="search-bar">
            <select [(ngModel)]="searchBy" (change)="loadList()" aria-label="Search field">
              <option value="all">All fields</option>
              <option value="first_name">First name</option>
              <option value="last_name">Last name</option>
              <option value="learner_no">Learner No</option>
              <option value="class">Class</option>
              <option value="guardian_name">Guardian</option>
              <option value="guardian_phone">Phone</option>
              <option value="notes">Notes</option>
            </select>
            <input
              type="search"
              [(ngModel)]="searchQuery"
              (input)="loadList()"
              placeholder="Search learners…"
              aria-label="Search learners"
            />
            <select [(ngModel)]="filterClassId" (change)="loadList()" aria-label="Filter by class">
              <option [ngValue]="null">All classes</option>
              @for (c of classes(); track c.id) {
                <option [ngValue]="c.id">{{ c.code }}</option>
              }
            </select>
          </search>

          <div class="table-wrapper list-scroll" tabindex="0" role="region" aria-label="Learners list">
            <table class="data-table">
              <thead>
                <tr>
                  <th (click)="toggleSort('name')" class="sortable">Learner</th>
                  <th (click)="toggleSort('class_code')" class="sortable">Class</th>
                  <th (click)="toggleSort('attendance_pct')" class="num sortable">Att.</th>
                  <th (click)="toggleSort('term_average')" class="num sortable">Avg</th>
                  <th (click)="toggleSort('balance_minor')" class="num sortable">Bal.</th>
                  <th (click)="toggleSort('flags')" class="num sortable">Flags</th>
                </tr>
              </thead>
              <tbody>
                @if (loadingList()) {
                  <tr><td colspan="6" class="empty-cell">Loading…</td></tr>
                } @else if (!sortedLearners().length) {
                  <tr><td colspan="6" class="empty-cell">No learners match your filter.</td></tr>
                } @else {
                  @for (l of sortedLearners(); track l.id) {
                    <tr
                      class="click-row"
                      [class.selected]="selectedId() === l.id"
                      (click)="selectLearner(l.id)"
                    >
                      <th>{{ l.first_name }} {{ l.last_name }}</th>
                      <td>{{ l.class_code }}</td>
                      <td class="num">{{ l.attendance_pct !== null ? (l.attendance_pct * 100).toFixed(0) + '%' : '-' }}</td>
                      <td class="num">{{ l.term_average !== null ? l.term_average.toFixed(1) : '-' }}</td>
                      <td class="num">{{ formatMoney(l.balance_minor) }}</td>
                      <td class="num">
                        @if (l.is_at_risk) {
                          <span class="badge badge-red">{{ l.flags }}</span>
                        } @else if (l.is_watch_list) {
                          <span class="badge badge-copper">1</span>
                        }
                      </td>
                    </tr>
                  }
                }
              </tbody>
            </table>
          </div>
        </section>

        <!-- Middle pane: Profile card + tabs -->
        <section class="card detail-pane">
          <div class="profile-head">
            <div class="avatar-box">
              @if (photoDataUrl(); as url) {
                <img [src]="url" alt="Learner photo" class="avatar-img" />
              } @else {
                <div class="avatar-initials">{{ initials() }}</div>
              }
            </div>
            <div class="profile-meta">
              <div class="profile-title-row">
                <h2>{{ isNew() ? 'New Learner' : (form.first_name + ' ' + form.last_name) }}</h2>
                @if (!isNew() && detail(); as d) {
                  @if (d.is_at_risk) {
                    <span class="badge badge-red">AT RISK · {{ d.flags }} FLAGS</span>
                  } @else if (d.is_watch_list) {
                    <span class="badge badge-copper">WATCH LIST · 1 FLAG</span>
                  } @else {
                    <span class="badge badge-green">ON TRACK</span>
                  }
                }
              </div>
              <p class="hint">
                @if (!isNew() && detail(); as d) {
                  {{ d.class_code }} · {{ d.learner_no }} · Guardian: {{ d.guardian_name || '—' }}
                  @if (d.guardian_phone) { · {{ d.guardian_phone }} }
                } @else {
                  Fill in the Details tab and click Save.
                }
              </p>
              @if (!isNew() && detail(); as d) {
                <div class="mini-kpis">
                  <div class="mini-kpi">
                    <strong>{{ d.attendance_pct !== null ? (d.attendance_pct * 100).toFixed(0) + '%' : '-' }}</strong>
                    <span>Attendance</span>
                  </div>
                  <div class="mini-kpi">
                    <strong>{{ d.term_average !== null ? d.term_average.toFixed(1) : '-' }}</strong>
                    <span>Term avg</span>
                  </div>
                  <div class="mini-kpi">
                    <strong>{{ formatMoney(d.balance_minor) }}</strong>
                    <span>Balance</span>
                  </div>
                </div>
              }
            </div>
          </div>

          @if (!isNew() && canEdit()) {
            <div class="photo-actions">
              <button type="button" class="btn btn-secondary btn-sm" (click)="uploadPhoto()">Add / Change Photo…</button>
              @if (detail()?.photo_filename) {
                <button type="button" class="btn btn-secondary btn-sm" (click)="removePhoto()">Remove Photo</button>
              }
            </div>
          }

          <div class="tabs" role="tablist">
            <button type="button" role="tab" [attr.aria-selected]="tab() === 'details'" [class.active]="tab() === 'details'" (click)="tab.set('details')">Details</button>
            <button type="button" role="tab" [attr.aria-selected]="tab() === 'payments'" [class.active]="tab() === 'payments'" (click)="tab.set('payments')">
              Payments ({{ detail()?.payments?.length || 0 }})
            </button>
            <button type="button" role="tab" [attr.aria-selected]="tab() === 'plans'" [class.active]="tab() === 'plans'" (click)="tab.set('plans')">
              Payment Plans ({{ detail()?.payment_plans?.length || 0 }})
            </button>
          </div>

          @switch (tab()) {
            @case ('details') {
              <form class="form-grid" (ngSubmit)="save()">
                <div class="field">
                  <label for="l-no">Learner No *</label>
                  <input id="l-no" name="learner_no" [(ngModel)]="form.learner_no" required [disabled]="!canEdit()" />
                </div>
                <div class="field">
                  <label for="l-class">Class *</label>
                  <select id="l-class" name="class_id" [(ngModel)]="form.class_id" required [disabled]="!canEdit()">
                    @for (c of classes(); track c.id) {
                      <option [ngValue]="c.id">{{ c.code }} ({{ c.grade_name }})</option>
                    }
                  </select>
                </div>
                <div class="field">
                  <label for="l-first">First Name *</label>
                  <input id="l-first" name="first_name" [(ngModel)]="form.first_name" required [disabled]="!canEdit()" />
                </div>
                <div class="field">
                  <label for="l-last">Last Name</label>
                  <input id="l-last" name="last_name" [(ngModel)]="form.last_name" [disabled]="!canEdit()" />
                </div>
                <div class="field">
                  <label for="l-dob">Date of Birth</label>
                  <input id="l-dob" name="dob" type="date" [(ngModel)]="form.dob" [disabled]="!canEdit()" />
                </div>
                <div class="field">
                  <label for="l-gender">Gender</label>
                  <select id="l-gender" name="gender" [(ngModel)]="form.gender" [disabled]="!canEdit()">
                    <option value="">—</option>
                    @for (g of lookupValues('gender'); track g) {
                      <option [value]="g">{{ g }}</option>
                    }
                  </select>
                </div>
                <div class="field">
                  <label for="l-status">Status</label>
                  <select id="l-status" name="status" [(ngModel)]="form.status" [disabled]="!canEdit()">
                    @for (s of lookupValues('student_status'); track s) {
                      <option [value]="s">{{ s }}</option>
                    }
                  </select>
                </div>
                <div class="field">
                  <label for="l-enrol">Enrolment Date</label>
                  <input id="l-enrol" name="enrolment_date" type="date" [(ngModel)]="form.enrolment_date" [disabled]="!canEdit()" />
                </div>

                @if (lists()?.optional_fees?.length) {
                  <div class="field span-2">
                    <label>Optional Fees</label>
                    <div class="check-row">
                      @for (opt of lists()!.optional_fees; track opt.id) {
                        <label class="checkbox-inline">
                          <input
                            type="checkbox"
                            [checked]="form.optional_fee_ids.includes(opt.id)"
                            [disabled]="!canEdit()"
                            (change)="toggleOptionalFee(opt.id, $any($event.target).checked)"
                          />
                          {{ opt.name }} ({{ formatMoney(opt.amount_minor) }})
                        </label>
                      }
                    </div>
                  </div>
                }

                <div class="field">
                  <label for="g-name">Guardian Name</label>
                  <input id="g-name" name="guardian_name" [(ngModel)]="form.guardian_name" [disabled]="!canEdit()" />
                </div>
                <div class="field">
                  <label for="g-rel">Relationship</label>
                  <select id="g-rel" name="guardian_relationship" [(ngModel)]="form.guardian_relationship" [disabled]="!canEdit()">
                    <option value="">—</option>
                    @for (r of lookupValues('relationship'); track r) {
                      <option [value]="r">{{ r }}</option>
                    }
                  </select>
                </div>
                <div class="field">
                  <label for="g-phone">Guardian Phone</label>
                  <input id="g-phone" name="guardian_phone" [(ngModel)]="form.guardian_phone" [disabled]="!canEdit()" />
                </div>
                <div class="field">
                  <label for="g-email">Guardian Email</label>
                  <input id="g-email" name="guardian_email" type="email" [(ngModel)]="form.guardian_email" [disabled]="!canEdit()" />
                </div>
                <div class="field span-2">
                  <label for="g-addr">Address</label>
                  <input id="g-addr" name="guardian_address" [(ngModel)]="form.guardian_address" [disabled]="!canEdit()" />
                </div>
                <div class="field span-2">
                  <label for="l-med">Medical Note</label>
                  <input id="l-med" name="medical_note" [(ngModel)]="form.medical_note" [disabled]="!canEdit()" />
                </div>
                <div class="field span-2">
                  <label for="l-notes">Notes</label>
                  <textarea id="l-notes" name="notes" rows="2" [(ngModel)]="form.notes" [disabled]="!canEdit()"></textarea>
                </div>

                @if (canEdit()) {
                  <div class="actions span-2">
                    @if (!isNew()) {
                      <button type="button" class="btn btn-secondary btn-sm" (click)="archiveDialog.showModal()">Archive</button>
                    }
                    <button type="submit" class="btn btn-primary btn-sm" [disabled]="saving()">
                      {{ saving() ? 'Saving…' : 'Save Learner' }}
                    </button>
                  </div>
                }
              </form>
            }

            @case ('payments') {
              <div class="table-wrapper" tabindex="0" role="region" aria-label="Learner payments">
                <table class="data-table">
                  <thead>
                    <tr><th>Receipt</th><th>Date</th><th>Term</th><th>Method</th><th class="num">Amount</th></tr>
                  </thead>
                  <tbody>
                    @if (!detail()?.payments?.length) {
                      <tr><td colspan="5" class="empty-cell">No payments recorded yet.</td></tr>
                    } @else {
                      @for (p of detail()!.payments; track p.id) {
                        <tr [class.voided]="p.voided">
                          <th>{{ p.receipt_no }} @if (p.voided) { <span class="badge badge-red">VOID</span> }</th>
                          <td>{{ p.payment_date }}</td>
                          <td>{{ p.term_name }}</td>
                          <td>{{ p.pay_method_name }}</td>
                          <td class="num">{{ formatMoney(p.amount_minor) }}</td>
                        </tr>
                      }
                    }
                  </tbody>
                </table>
              </div>
              <p class="hint">Record new payments and void receipts from the Fees & Receipts screen (Phase 5).</p>
            }

            @case ('plans') {
              @if (canEdit() && !isNew()) {
                <form class="plan-form" (ngSubmit)="savePlan()">
                  <div class="field">
                    <label for="pl-term">Term</label>
                    <select id="pl-term" name="pl_term" [(ngModel)]="planForm.term_id">
                      @for (t of lists()?.terms || []; track t.id) {
                        <option [ngValue]="t.id">{{ t.name }}</option>
                      }
                    </select>
                  </div>
                  <div class="field">
                    <label for="pl-amt">Instalment</label>
                    <input id="pl-amt" name="pl_amt" type="number" step="0.01" min="0" [(ngModel)]="planForm.instalment_major" />
                  </div>
                  <div class="field">
                    <label for="pl-next">Next Due</label>
                    <input id="pl-next" name="pl_next" type="date" [(ngModel)]="planForm.next_due_date" required />
                  </div>
                  <div class="field">
                    <label for="pl-note">Note</label>
                    <input id="pl-note" name="pl_note" [(ngModel)]="planForm.note" />
                  </div>
                  <button type="submit" class="btn btn-primary btn-sm">Add Plan</button>
                </form>
              }
              <div class="table-wrapper" tabindex="0" role="region" aria-label="Payment plans">
                <table class="data-table">
                  <thead>
                    <tr><th>Term</th><th>Agreed</th><th class="num">Instalment</th><th>Next Due</th><th>Status</th><th></th></tr>
                  </thead>
                  <tbody>
                    @if (!detail()?.payment_plans?.length) {
                      <tr><td colspan="6" class="empty-cell">No payment plans.</td></tr>
                    } @else {
                      @for (pl of detail()!.payment_plans; track pl.id) {
                        <tr>
                          <th>{{ pl.term_name }}</th>
                          <td>{{ pl.agreed_on }}</td>
                          <td class="num">{{ formatMoney(pl.instalment_minor) }}</td>
                          <td>{{ pl.next_due_date }}</td>
                          <td>
                            <span class="badge" [class.badge-green]="pl.active" [class.badge-muted]="!pl.active">
                              {{ pl.active ? 'Active' : 'Closed' }}
                            </span>
                          </td>
                          <td class="num">
                            @if (pl.active && canEdit()) {
                              <button type="button" class="btn btn-secondary btn-sm" (click)="closePlan(pl.id)">Close</button>
                            }
                          </td>
                        </tr>
                      }
                    }
                  </tbody>
                </table>
              </div>
            }
          }
        </section>

        <!-- Right pane: Term at a glance -->
        <aside class="card glance-pane">
          <div class="glance-head">
            <span class="eyebrow">{{ glance()?.term_name || 'TERM' }} AT A GLANCE</span>
            <h3>{{ detail() ? (detail()!.first_name + ' ' + detail()!.last_name) : 'No learner selected' }}</h3>
          </div>

          @if (glance(); as g) {
            <div class="glance-section">
              <h4>Marks by subject</h4>
              @for (b of g.subject_bars; track b.subject_id) {
                <div class="bar-row">
                  <span class="bar-label">{{ b.subject_name }}</span>
                  <div class="bar-track">
                    @if (b.class_average !== null) {
                      <div class="bar-marker" [style.left.%]="b.class_average" [title]="'Class avg ' + b.class_average"></div>
                    }
                    @if (b.mark !== null) {
                      <div class="bar-fill" [style.width.%]="b.mark"></div>
                    }
                  </div>
                  <span class="bar-val">{{ b.mark !== null ? b.mark : '-' }}</span>
                </div>
              }
            </div>

            <div class="glance-section">
              <h4>Attendance by week</h4>
              <div class="week-bars">
                @for (w of g.weekly_attendance; track w.label) {
                  <div class="week-col">
                    <div class="week-track">
                      <div class="week-fill" [style.height.%]="w.pct * 100" [class.low]="w.pct < 0.9"></div>
                    </div>
                    <span>{{ w.label }}</span>
                  </div>
                }
              </div>
            </div>

            <div class="glance-section">
              <h4>Last 10 school days</h4>
              <div class="day-chips">
                @for (d of g.last_10_days; track d.date) {
                  <div class="day-chip">
                    <span class="chip-box" [attr.data-mark]="d.mark">{{ d.mark === 'P' ? '✓' : d.mark }}</span>
                    <small>{{ d.date }}</small>
                  </div>
                }
              </div>
            </div>

            <div class="glance-section">
              <h4>Fees · {{ g.term_name }}</h4>
              @if (!g.use_fees) {
                <p class="hint">Fees are switched off in Settings.</p>
              } @else if (g.billed_minor <= 0) {
                <p class="hint">No fees billed this term.</p>
              } @else {
                <div class="fee-bar">
                  <div class="fee-fill" [style.width.%]="feePaidPct(g)"></div>
                </div>
                <p class="hint">
                  Paid {{ formatMoney(g.paid_minor) }} of {{ formatMoney(g.billed_minor) }} ·
                  <strong>{{ g.balance_minor <= 0 ? 'Paid in full' : formatMoney(g.balance_minor) + ' (' + g.fee_status + ')' }}</strong>
                </p>
              }
            </div>
          } @else {
            <p class="hint">Select a learner from the list to see their marks, attendance trend, and fees.</p>
          }
        </aside>
      </div>

      <dialog #archiveDialog aria-labelledby="arch-title">
        <div class="dialog-body">
          <h1 id="arch-title">Archive {{ form.first_name }} {{ form.last_name }}?</h1>
          <p>The learner is marked Left and hidden from active lists. All payments, marks, and attendance history are kept.</p>
          <div class="field">
            <label for="arch-reason">Reason (optional)</label>
            <input id="arch-reason" [(ngModel)]="archiveReason" />
          </div>
          <div class="dialog-actions">
            <button type="button" class="btn btn-secondary" autofocus (click)="archiveDialog.close()">Cancel</button>
            <button type="button" class="btn btn-danger" (click)="confirmArchive()">Archive Learner</button>
          </div>
        </div>
      </dialog>
    </div>
  `,
  styles: `
    .page { display: flex; flex-direction: column; gap: 0.85rem; }
    .page-head { display: flex; align-items: flex-end; justify-content: space-between; gap: 1rem; flex-wrap: wrap; }
    h1 { margin: 0; font-size: 1.35rem; color: var(--plum-900); }
    h2 { margin: 0; font-size: 1.1rem; color: var(--plum-900); }
    h3 { margin: 0.1rem 0 0; font-size: 1rem; color: #fff; }
    h4 { margin: 0 0 0.4rem; font-size: 0.78rem; text-transform: uppercase; letter-spacing: 0.04em; color: var(--ink-500); }
    .subtitle { margin: 0.1rem 0 0; color: var(--ink-500); font-size: 0.85rem; }
    .head-actions { display: flex; gap: 0.45rem; }

    .split-layout {
      display: grid;
      grid-template-columns: minmax(300px, 1.05fr) minmax(360px, 1.2fr) minmax(240px, 0.85fr);
      gap: 0.85rem;
      align-items: start;
    }

    .list-pane { padding: 0.85rem; display: flex; flex-direction: column; gap: 0.65rem; }
    .search-bar { display: grid; grid-template-columns: 105px 1fr 90px; gap: 0.35rem; }
    .search-bar input, .search-bar select { min-height: 32px; padding: 0.25rem 0.45rem; border: 1px solid #8f809b; border-radius: var(--radius-sm); font-size: 0.82rem; }
    .list-scroll { max-height: 68vh; }
    .sortable { cursor: pointer; }
    .click-row { cursor: pointer; }
    .click-row.selected { background: var(--plum-100); }
    .empty-cell { text-align: center; color: var(--ink-500); padding: 1.5rem; }

    .detail-pane { display: flex; flex-direction: column; gap: 0.85rem; }
    .profile-head { display: flex; gap: 0.85rem; align-items: center; }
    .avatar-box { width: 64px; height: 64px; border-radius: 12px; overflow: hidden; background: var(--plum-100); display: grid; place-items: center; flex-shrink: 0; border: 1px solid var(--border); }
    .avatar-img { width: 100%; height: 100%; object-fit: cover; }
    .avatar-initials { font-size: 1.35rem; font-weight: 800; color: var(--plum-800); }
    .profile-meta { flex: 1; min-width: 0; }
    .profile-title-row { display: flex; align-items: center; gap: 0.5rem; flex-wrap: wrap; }
    .mini-kpis { display: flex; gap: 0.6rem; margin-top: 0.4rem; }
    .mini-kpi { background: var(--plum-50); border: 1px solid var(--border); border-radius: 6px; padding: 0.25rem 0.55rem; display: flex; flex-direction: column; line-height: 1.15; }
    .mini-kpi strong { font-size: 0.92rem; color: var(--plum-900); }
    .mini-kpi span { font-size: 0.7rem; color: var(--ink-500); }
    .photo-actions { display: flex; gap: 0.4rem; }

    .tabs { display: flex; gap: 0.3rem; border-bottom: 1px solid var(--border); padding-bottom: 0.35rem; }
    .tabs button { background: transparent; border: 0; padding: 0.35rem 0.7rem; border-radius: var(--radius-sm); font-weight: 600; font-size: 0.84rem; color: var(--ink-600); cursor: pointer; }
    .tabs button.active { background: var(--copper-500); color: #fff; }

    .form-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0.65rem; }
    .span-2 { grid-column: 1 / -1; }
    .check-row { display: flex; gap: 0.75rem; flex-wrap: wrap; }
    .checkbox-inline { display: inline-flex; align-items: center; gap: 0.35rem; font-size: 0.84rem; font-weight: 500; }
    .actions { display: flex; justify-content: flex-end; gap: 0.5rem; padding-top: 0.25rem; }
    .voided { opacity: 0.55; text-decoration: line-through; }

    .plan-form { display: grid; grid-template-columns: 1fr 1fr; gap: 0.5rem; margin-bottom: 0.65rem; align-items: end; }

    .glance-pane { padding: 0; overflow: hidden; }
    .glance-head { background: var(--plum-900); padding: 0.75rem 1rem; }
    .eyebrow { font-size: 0.68rem; font-weight: 800; letter-spacing: 0.06em; color: var(--copper-300); }
    .glance-section { padding: 0.75rem 1rem; border-bottom: 1px solid #efe9f4; }
    .glance-section:last-child { border-bottom: 0; }

    .bar-row { display: grid; grid-template-columns: 92px 1fr 28px; align-items: center; gap: 0.4rem; margin-bottom: 0.32rem; font-size: 0.78rem; }
    .bar-label { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .bar-track { position: relative; height: 9px; background: var(--plum-50); border-radius: 4px; overflow: hidden; }
    .bar-fill { height: 100%; background: var(--plum-700); border-radius: 4px; }
    .bar-marker { position: absolute; top: 0; bottom: 0; width: 2px; background: var(--copper-500); z-index: 1; }
    .bar-val { text-align: right; font-variant-numeric: tabular-nums; font-weight: 600; }

    .week-bars { display: flex; align-items: flex-end; gap: 0.3rem; height: 70px; }
    .week-col { flex: 1; display: flex; flex-direction: column; align-items: center; gap: 0.15rem; font-size: 0.65rem; color: var(--ink-500); }
    .week-track { width: 100%; height: 52px; background: var(--plum-50); border-radius: 3px; display: flex; align-items: flex-end; overflow: hidden; }
    .week-fill { width: 100%; background: var(--plum-600); }
    .week-fill.low { background: var(--copper-500); }

    .day-chips { display: grid; grid-template-columns: repeat(5, 1fr); gap: 0.3rem; }
    .day-chip { display: flex; flex-direction: column; align-items: center; gap: 0.1rem; }
    .chip-box { width: 100%; height: 22px; border-radius: 4px; font-size: 0.75rem; font-weight: 800; display: grid; place-items: center; background: var(--green-100); color: var(--green-700); }
    .chip-box[data-mark='A'] { background: var(--red-700); color: #fff; }
    .chip-box[data-mark='L'] { background: #d99a1e; color: #fff; }
    .chip-box[data-mark='E'] { background: #8a7f96; color: #fff; }
    .day-chip small { font-size: 0.64rem; color: var(--ink-500); }

    .fee-bar { height: 10px; background: var(--plum-100); border-radius: 5px; overflow: hidden; margin-bottom: 0.35rem; }
    .fee-fill { height: 100%; background: var(--green-700); }

    .dialog-body { padding: 1.25rem; display: flex; flex-direction: column; gap: 0.75rem; }
    .dialog-body h1 { font-size: 1.1rem; }
    .dialog-body p { margin: 0; color: var(--ink-600); }
    .dialog-actions { display: flex; justify-content: flex-end; gap: 0.5rem; }
    .hint { margin: 0; font-size: 0.78rem; color: var(--ink-500); }
  `,
})
export class LearnersComponent implements OnInit {
  readonly state = inject(AppStateService);
  private readonly api = inject(TauriApiService);
  private readonly route = inject(ActivatedRoute);

  @ViewChild('archiveDialog') archiveDialog?: ElementRef<HTMLDialogElement>;

  readonly learners = signal<LearnerListItem[]>([]);
  readonly classes = signal<ClassListItem[]>([]);
  readonly lists = signal<AdminLists | null>(null);
  readonly settings = signal<Record<string, string>>({});
  readonly selectedId = signal<number | null>(null);
  readonly detail = signal<LearnerDetail | null>(null);
  readonly glance = signal<LearnerTermGlance | null>(null);
  readonly photoDataUrl = signal<string | null>(null);
  readonly isNew = signal(false);
  readonly tab = signal<LearnerTab>('details');
  readonly loadingList = signal(false);
  readonly saving = signal(false);
  readonly error = signal<string | null>(null);
  readonly notice = signal<string | null>(null);
  readonly sortKey = signal<SortKey>('name');
  readonly sortDir = signal<'asc' | 'desc'>('asc');

  searchQuery = '';
  searchBy = 'all';
  filterClassId: number | null = null;
  archiveReason = '';

  form = this.emptyForm();
  planForm = { term_id: 0, instalment_major: 0, next_due_date: '', note: '' };

  readonly canEdit = computed(() => {
    const r = this.state.user()?.role;
    return r === 'admin' || r === 'office';
  });

  readonly initials = computed(() => {
    const f = this.form.first_name?.trim()?.[0] ?? '';
    const l = this.form.last_name?.trim()?.[0] ?? '';
    return (f + l).toUpperCase() || '+';
  });

  readonly sortedLearners = computed(() => {
    const key = this.sortKey();
    const dir = this.sortDir() === 'asc' ? 1 : -1;
    return [...this.learners()].sort((a, b) => {
      if (key === 'name') return (`${a.first_name} ${a.last_name}`).localeCompare(`${b.first_name} ${b.last_name}`) * dir;
      if (key === 'class_code') return a.class_code.localeCompare(b.class_code) * dir;
      const av = a[key] ?? -1;
      const bv = b[key] ?? -1;
      return (av < bv ? -1 : av > bv ? 1 : 0) * dir;
    });
  });

  private emptyForm() {
    return {
      learner_no: '',
      first_name: '',
      last_name: '',
      class_id: 0,
      dob: '',
      gender: '',
      status: 'Active',
      enrolment_date: this.state.clock()?.today || '',
      medical_note: '',
      notes: '',
      guardian_name: '',
      guardian_relationship: '',
      guardian_phone: '',
      guardian_email: '',
      guardian_address: '',
      optional_fee_ids: [] as number[],
    };
  }

  async ngOnInit(): Promise<void> {
    try {
      const [classes, lists, settings] = await Promise.all([
        this.api.classesList(),
        this.api.adminListsGet(),
        this.api.settingsGetAll(),
      ]);
      this.classes.set(classes);
      this.lists.set(lists);
      this.settings.set(settings);
      if (lists.terms.length) {
        this.planForm.term_id = Number(settings['current_term_id']) || lists.terms[0].id;
      }
      await this.loadList();

      const qId = Number(this.route.snapshot.queryParamMap.get('id'));
      if (qId) {
        await this.selectLearner(qId);
      } else if (this.learners().length) {
        await this.selectLearner(this.learners()[0].id);
      }
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async loadList(): Promise<void> {
    this.loadingList.set(true);
    try {
      const items = await this.api.learnersList({
        search: this.searchQuery || null,
        search_by: this.searchBy,
        class_id: this.filterClassId,
      });
      this.learners.set(items);
    } catch (err) {
      this.error.set(extractError(err));
    } finally {
      this.loadingList.set(false);
    }
  }

  async selectLearner(id: number): Promise<void> {
    this.isNew.set(false);
    this.selectedId.set(id);
    this.error.set(null);
    this.notice.set(null);
    try {
      const [detail, glance] = await Promise.all([
        this.api.learnerGetDetail(id),
        this.api.learnerTermGlance(id).catch(() => null),
      ]);
      this.detail.set(detail);
      this.glance.set(glance);
      this.form = {
        learner_no: detail.learner_no,
        first_name: detail.first_name,
        last_name: detail.last_name,
        class_id: detail.class_id ?? (this.classes()[0]?.id || 0),
        dob: detail.dob || '',
        gender: detail.gender,
        status: detail.status,
        enrolment_date: detail.enrolment_date || '',
        medical_note: detail.medical_note,
        notes: detail.notes,
        guardian_name: detail.guardian_name,
        guardian_relationship: detail.guardian_relationship,
        guardian_phone: detail.guardian_phone,
        guardian_email: detail.guardian_email,
        guardian_address: detail.guardian_address,
        optional_fee_ids: [...detail.optional_fee_ids],
      };
      if (detail.photo_filename) {
        this.photoDataUrl.set(await this.api.photoReadDataUrl(detail.photo_filename).catch(() => null));
      } else {
        this.photoDataUrl.set(null);
      }
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  startNew(): void {
    this.isNew.set(true);
    this.selectedId.set(null);
    this.detail.set(null);
    this.glance.set(null);
    this.photoDataUrl.set(null);
    this.tab.set('details');
    this.form = { ...this.emptyForm(), class_id: this.classes()[0]?.id || 0 };
  }

  toggleOptionalFee(id: number, checked: boolean): void {
    if (checked && !this.form.optional_fee_ids.includes(id)) {
      this.form.optional_fee_ids = [...this.form.optional_fee_ids, id];
    } else if (!checked) {
      this.form.optional_fee_ids = this.form.optional_fee_ids.filter((x) => x !== id);
    }
  }

  async save(): Promise<void> {
    this.saving.set(true);
    this.error.set(null);
    this.notice.set(null);
    try {
      const id = await this.api.learnerSave({
        id: this.isNew() ? null : this.selectedId(),
        ...this.form,
        dob: this.form.dob || null,
        enrolment_date: this.form.enrolment_date || null,
      });
      await this.loadList();
      await this.selectLearner(id);
      await this.state.refreshShell();
      this.notice.set('Learner saved.');
    } catch (err) {
      this.error.set(extractError(err));
    } finally {
      this.saving.set(false);
    }
  }

  async confirmArchive(): Promise<void> {
    const id = this.selectedId();
    if (!id) return;
    this.archiveDialog?.nativeElement.close();
    try {
      await this.api.learnerArchive(id, this.archiveReason || null);
      this.archiveReason = '';
      await this.loadList();
      await this.state.refreshShell();
      if (this.learners().length) {
        await this.selectLearner(this.learners()[0].id);
      } else {
        this.startNew();
      }
      this.notice.set('Learner archived.');
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async uploadPhoto(): Promise<void> {
    const id = this.selectedId();
    if (!id) return;
    const path = await this.api.pickImageFile();
    if (!path) return;
    try {
      const filename = await this.api.learnerSetPhoto(id, path);
      this.photoDataUrl.set(await this.api.photoReadDataUrl(filename));
      this.notice.set('Photo updated.');
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async removePhoto(): Promise<void> {
    const id = this.selectedId();
    if (!id) return;
    try {
      await this.api.learnerRemovePhoto(id);
      this.photoDataUrl.set(null);
      await this.selectLearner(id);
      this.notice.set('Photo removed.');
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async savePlan(): Promise<void> {
    const id = this.selectedId();
    if (!id || !this.planForm.next_due_date) return;
    try {
      await this.api.paymentPlanSave({
        learner_id: id,
        term_id: this.planForm.term_id,
        agreed_on: this.state.clock()?.today || new Date().toISOString().slice(0, 10),
        instalment_minor: Math.round(this.planForm.instalment_major * 100),
        next_due_date: this.planForm.next_due_date,
        note: this.planForm.note,
      });
      this.planForm.note = '';
      this.planForm.instalment_major = 0;
      await this.selectLearner(id);
      await this.state.refreshShell();
      this.notice.set('Payment plan added.');
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async closePlan(planId: number): Promise<void> {
    const id = this.selectedId();
    if (!id) return;
    try {
      await this.api.paymentPlanClose(planId);
      await this.selectLearner(id);
      await this.state.refreshShell();
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async exportAs(format: 'csv' | 'xlsx'): Promise<void> {
    const dest = await this.api.saveExportFile('skulli-learners', format);
    if (!dest) return;
    try {
      const count = await this.api.exportList('learners', format, dest, this.searchQuery || undefined);
      this.notice.set(`Exported ${count} learners to ${dest}.`);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  toggleSort(key: SortKey): void {
    if (this.sortKey() === key) {
      this.sortDir.set(this.sortDir() === 'asc' ? 'desc' : 'asc');
    } else {
      this.sortKey.set(key);
      this.sortDir.set('asc');
    }
  }

  lookupValues(category: string): string[] {
    return (this.lists()?.lookup_items ?? [])
      .filter((i) => i.category === category && i.active)
      .map((i) => i.value);
  }

  feePaidPct(g: LearnerTermGlance): number {
    if (g.billed_minor <= 0) return 0;
    return Math.min(100, Math.max(0, (g.paid_minor / g.billed_minor) * 100));
  }

  formatMoney(minor: number): string {
    const sym = this.settings()['currency_symbol'] || '$';
    const dec = Number(this.settings()['currency_decimals'] ?? '0');
    return `${sym}${(minor / 100).toLocaleString(undefined, {
      minimumFractionDigits: dec,
      maximumFractionDigits: dec,
    })}`;
  }
}

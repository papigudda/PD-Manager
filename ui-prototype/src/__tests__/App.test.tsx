import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../App';

describe('PD Manager Native Desktop UI', () => {
  it('renders Full Desktop 3-pane workspace with PD Manager brand and rows', () => {
    render(<App />);
    expect(screen.getByText('PD Manager')).toBeInTheDocument();
    expect(screen.getAllByText('ubuntu-26.04-desktop-amd64.iso').length).toBeGreaterThanOrEqual(1);
    expect(screen.getByTestId('inspector-panel')).toBeInTheDocument();
  });

  it('switches between Full Desktop, Snap Sidebar, and Floating Pill modes', () => {
    render(<App />);

    fireEvent.click(screen.getByRole('button', { name: 'Snap Sidebar' }));
    expect(screen.getByTestId('snap-sidebar-view')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Pill' }));
    expect(screen.getByTestId('floating-pill-view')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Full Desktop' }));
    expect(screen.getByTestId('inspector-panel')).toBeInTheDocument();
  });

  it('switches inspector tabs including Remote ZIP tree and downloads selected subset', () => {
    render(<App />);
    fireEvent.click(screen.getByRole('tab', { name: 'Remote ZIP' }));
    expect(screen.getByPlaceholderText('Filter files in archive...')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: /Download Selected/i }));
    expect(screen.getAllByText(/dataset-v4\.2-partial/i).length).toBeGreaterThanOrEqual(1);
  });

  it('shows Empty state on unmatched search and resets filters', () => {
    render(<App />);
    const search = screen.getByLabelText('Search downloads');
    fireEvent.change(search, { target: { value: 'no-match-xyz' } });

    expect(screen.getByTestId('empty-state')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Reset Filters' }));
    expect(screen.queryByTestId('empty-state')).not.toBeInTheDocument();
  });

  it('recovers expired 403 link and adds task via New Download modal', () => {
    render(<App />);
    fireEvent.click(screen.getByRole('button', { name: /Refresh Link/i }));
    expect(screen.queryByRole('button', { name: /Refresh Link/i })).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: /New Download/i }));
    fireEvent.click(screen.getByRole('button', { name: 'Start Download' }));
    expect(screen.getAllByText('llvm-20.1.0-src.tar.xz').length).toBeGreaterThanOrEqual(1);
  });

  it('opens Scheduler, Test Capture, and 7-tab Settings toggling Obsidian Dark theme', () => {
    render(<App />);

    fireEvent.click(screen.getByRole('button', { name: /Scheduler/i }));
    expect(screen.getByRole('dialog', { name: 'Queue Scheduler' })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Save Schedule' }));

    fireEvent.click(screen.getByRole('button', { name: /Test Capture/i }));
    expect(screen.getByRole('dialog', { name: 'Browser Download Intercepted' })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Download Now' }));

    fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
    expect(screen.getByRole('dialog', { name: 'Settings' })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Obsidian Dark' }));
    expect(document.documentElement.getAttribute('data-theme')).toBe('dark');
    fireEvent.click(screen.getByRole('button', { name: 'Done' }));
  });
});

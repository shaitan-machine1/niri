// SPDX-License-Identifier: GPL-3.0-only
//! Native caller-driven power observation. No login1 connection or executor.
use std::time::Duration;

use calloop::timer::{TimeoutAction, Timer};
use seat_power::{Client, Event, Snapshot};

use crate::niri::State;

pub enum Login1ToNiri {
    LidClosedChanged(bool),
    PrepareForSleep(bool),
}

fn publish_snapshot(state: &mut State, snapshot: Snapshot) {
    state.on_login1_msg(Login1ToNiri::PrepareForSleep(snapshot.preparing_for_sleep));
    if let Some(closed) = snapshot.lid_closed {
        state.on_login1_msg(Login1ToNiri::LidClosedChanged(closed));
    }
}

fn dispatch(client: &Client, state: &mut State) -> anyhow::Result<()> {
    for event in client.dispatch()? {
        match event {
            Event::PrepareForSleep(active) => {
                state.on_login1_msg(Login1ToNiri::PrepareForSleep(active));
            }
            Event::Changed => {
                if let Some(closed) = client.snapshot()?.lid_closed {
                    state.on_login1_msg(Login1ToNiri::LidClosedChanged(closed));
                }
            }
            _ => (),
        }
    }
    Ok(())
}

pub fn start(state: &mut State) -> anyhow::Result<()> {
    let mut client = None;
    // Pump buffered signals too, not only descriptor readiness. Observation is
    // public; effect paths acquire their own actual-process access separately.
    // Reconnection pins a fresh provider and never replays an effect.
    state
        .niri
        .event_loop
        .insert_source(Timer::from_duration(Duration::ZERO), move |_, _, state| {
            if client.is_none() {
                let fresh = Client::observer()
                    .and_then(|fresh| fresh.snapshot().map(|snapshot| (fresh, snapshot)));
                match fresh {
                    Ok((fresh, snapshot)) => {
                        publish_snapshot(state, snapshot);
                        client = Some(fresh);
                    }
                    Err(error) => {
                        warn!("native power connection failed: {error:?}");
                        return TimeoutAction::ToDuration(Duration::from_secs(2));
                    }
                }
            }
            if let Err(error) = dispatch(client.as_ref().unwrap(), state) {
                warn!("native power observation lost: {error:?}");
                client = None;
                return TimeoutAction::ToDuration(Duration::from_secs(2));
            }
            TimeoutAction::ToDuration(Duration::from_millis(100))
        })
        .map_err(|error| anyhow::anyhow!("power timer insertion: {error}"))?;
    Ok(())
}

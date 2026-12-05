//! The online libraries, for a console that is signed out of the PlayStation Network and
//! has no network connected: libSceNet, libSceNetCtl, libSceSsl, libSceHttp and
//! libSceNpManager. Their objects are real (pools, sockets, contexts, requests, callbacks);
//! what would need a network or an account answers that there is none.

use crate::{Registry, RegistryError};

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    crate::startup_net::register(registry)?;
    let pools = crate::startup_net_pool::register(registry)?;
    crate::startup_net_socket::register(registry)?;
    crate::startup_netctl::register(registry)?;
    crate::startup_netctl_callbacks::register(registry)?;
    let ssl = crate::startup_ssl::register(registry)?;
    let http = crate::startup_http::register(registry, pools, ssl)?;
    crate::startup_http_request::register(registry, http)?;
    crate::startup_np::register(registry)?;
    let requests = crate::startup_np_requests::register(registry)?;
    crate::startup_np_checks::register(registry, requests)?;
    crate::startup_np_matching2::register(registry)?;
    crate::startup_rudp::register(registry)?;
    crate::startup_np_score::register(registry)?;
    let web_api = crate::startup_np_web_api::register(registry)?;
    crate::startup_np_web_api_requests::register(registry, web_api)?;
    crate::startup_np_web_api_np_id::register(registry)?;
    crate::startup_np_entitlement::register(registry)?;
    crate::startup_np_account::register(registry)
}

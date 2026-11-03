//! Editing SOME/IP service instance deployments.

use super::*;
use crate::model::{
    SomeIpArgument, SomeIpArgumentDirection, SomeIpConsumer, SomeIpEvent, SomeIpEventGroup,
    SomeIpField, SomeIpMethod, SomeIpSdConfig, SomeIpService, SomeIpServiceId,
};

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SomeIpServiceEdit {
    /// `None` creates a service; `Some(id)` replaces that service.
    pub id: Option<u32>,
    pub name: String,
    pub network: Option<u32>,
    pub provider: Option<u32>,
    pub service_id: u16,
    pub instance_id: u16,
    pub major_version: u8,
    pub minor_version: u32,
    #[serde(default)]
    pub event_groups: Vec<SomeIpEventGroupEdit>,
    #[serde(default)]
    pub methods: Vec<SomeIpMethodEdit>,
    #[serde(default)]
    pub fields: Vec<SomeIpFieldEdit>,
    #[serde(default)]
    pub consumers: Vec<SomeIpConsumerEdit>,
    #[serde(default)]
    pub sd: SomeIpSdConfigEdit,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SomeIpFieldEdit {
    pub id: u16,
    pub name: String,
    pub signal: Option<u32>,
    #[serde(default)]
    pub getter_id: Option<u16>,
    #[serde(default)]
    pub setter_id: Option<u16>,
    #[serde(default)]
    pub notifier_id: Option<u16>,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SomeIpConsumerEdit {
    pub ecu: u32,
    #[serde(default)]
    pub socket: Option<u32>,
    #[serde(default)]
    pub event_groups: Vec<u16>,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SomeIpSdConfigEdit {
    #[serde(default)]
    pub multicast_address: Option<String>,
    #[serde(default)]
    pub multicast_port: Option<u16>,
    #[serde(default)]
    pub ttl: Option<u32>,
    #[serde(default)]
    pub initial_delay_min: Option<u32>,
    #[serde(default)]
    pub initial_delay_max: Option<u32>,
    #[serde(default)]
    pub repetition_base: Option<u32>,
    #[serde(default)]
    pub repetition_max: Option<u32>,
    #[serde(default)]
    pub cyclic_offer_delay: Option<u32>,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SomeIpEventGroupEdit {
    pub id: u16,
    pub name: String,
    #[serde(default)]
    pub events: Vec<SomeIpEventEdit>,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SomeIpEventEdit {
    pub id: u16,
    pub name: String,
    pub signal: Option<u32>,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SomeIpMethodEdit {
    pub id: u16,
    pub name: String,
    #[serde(default)]
    pub arguments: Vec<SomeIpArgumentEdit>,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SomeIpArgumentEdit {
    pub name: String,
    pub signal: Option<u32>,
    #[serde(default)]
    pub direction: SomeIpArgumentDirection,
}

pub fn save_service(project: &mut Project, edit: &SomeIpServiceEdit) -> Result<u32, String> {
    let service = normalize(project, edit)?;
    let id = match edit.id {
        Some(id) => {
            let target = project
                .comm
                .someip_services
                .iter_mut()
                .find(|service| service.id.get() == id)
                .ok_or_else(|| "That SOME/IP service is no longer in the matrix.".to_string())?;
            *target = SomeIpService {
                id: SomeIpServiceId(id),
                ..service
            };
            id
        }
        None => {
            let id = project
                .comm
                .someip_services
                .iter()
                .map(|service| service.id.get())
                .max()
                .map(|high| high + 1)
                .unwrap_or(0);
            project.comm.someip_services.push(SomeIpService {
                id: SomeIpServiceId(id),
                ..service
            });
            id
        }
    };
    project.matrix_edited = true;
    project.touch();
    Ok(id)
}

pub fn delete_service(project: &mut Project, id: u32) -> bool {
    let before = project.comm.someip_services.len();
    project
        .comm
        .someip_services
        .retain(|service| service.id.get() != id);
    if project.comm.someip_services.len() == before {
        return false;
    }
    project.matrix_edited = true;
    project.touch();
    true
}

fn normalize(project: &Project, edit: &SomeIpServiceEdit) -> Result<SomeIpService, String> {
    let name = edit.name.trim();
    if name.is_empty() {
        return Err("A SOME/IP service needs a name.".into());
    }
    if project.comm.someip_services.iter().any(|service| {
        Some(service.id.get()) != edit.id && service.name.trim().eq_ignore_ascii_case(name)
    }) {
        return Err(format!(
            "{name} is already used by another SOME/IP service."
        ));
    }
    let network = edit.network.map(NetworkId);
    if let Some(network) = network
        && project.comm.network(network).is_none()
    {
        return Err("That service network is not in the matrix.".into());
    }
    let provider = edit.provider.map(EcuId);
    if let Some(provider) = provider
        && project.comm.ecu(provider).is_none()
    {
        return Err("That service provider ECU is not in the matrix.".into());
    }
    if project.comm.someip_services.iter().any(|service| {
        Some(service.id.get()) != edit.id
            && service.service_id == edit.service_id
            && service.instance_id == edit.instance_id
    }) {
        return Err(format!(
            "Service {} instance {} is already defined.",
            edit.service_id, edit.instance_id
        ));
    }
    let mut event_groups = vec![];
    for group in &edit.event_groups {
        let group_name = group.name.trim();
        if group_name.is_empty() {
            return Err("An event group needs a name.".into());
        }
        let mut events = vec![];
        for event in &group.events {
            let event_name = event.name.trim();
            if event_name.is_empty() {
                return Err("A service event needs a name.".into());
            }
            let signal = event.signal.map(IsignalId);
            if let Some(signal) = signal
                && project.comm.signal(signal).is_none()
            {
                return Err(format!(
                    "Signal of event {event_name} is not in the matrix."
                ));
            }
            events.push(SomeIpEvent {
                id: event.id,
                name: event_name.into(),
                signal,
            });
        }
        event_groups.push(SomeIpEventGroup {
            id: group.id,
            name: group_name.into(),
            events,
        });
    }
    let mut methods = vec![];
    for method in &edit.methods {
        let method_name = method.name.trim();
        if method_name.is_empty() {
            return Err("A service method needs a name.".into());
        }
        let mut arguments = vec![];
        for argument in &method.arguments {
            let argument_name = argument.name.trim();
            if argument_name.is_empty() {
                return Err(format!("An argument of {method_name} needs a name."));
            }
            let signal = argument.signal.map(IsignalId);
            if let Some(signal) = signal
                && project.comm.signal(signal).is_none()
            {
                return Err(format!(
                    "Signal of argument {argument_name} is not in the matrix."
                ));
            }
            arguments.push(SomeIpArgument {
                name: argument_name.into(),
                signal,
                direction: argument.direction,
            });
        }
        methods.push(SomeIpMethod {
            id: method.id,
            name: method_name.into(),
            arguments,
        });
    }
    let mut fields = vec![];
    for field in &edit.fields {
        let field_name = field.name.trim();
        if field_name.is_empty() {
            return Err("A service field needs a name.".into());
        }
        let signal = field.signal.map(IsignalId);
        if let Some(signal) = signal
            && project.comm.signal(signal).is_none()
        {
            return Err(format!(
                "Signal of field {field_name} is not in the matrix."
            ));
        }
        fields.push(SomeIpField {
            id: field.id,
            name: field_name.into(),
            signal,
            getter_id: field.getter_id,
            setter_id: field.setter_id,
            notifier_id: field.notifier_id,
        });
    }
    let group_ids: std::collections::HashSet<u16> =
        event_groups.iter().map(|group| group.id).collect();
    let mut consumers = vec![];
    for consumer in &edit.consumers {
        let ecu = EcuId(consumer.ecu);
        if project.comm.ecu(ecu).is_none() {
            return Err("A service consumer names an ECU that is not in the matrix.".into());
        }
        let socket = consumer.socket.map(crate::model::SocketAddressId);
        if let Some(socket) = socket {
            let Some(address) = project.comm.socket_address(socket) else {
                return Err("A service consumer names a socket that is not in the matrix.".into());
            };
            if let (Some(service_network), Some(socket_network)) = (network, address.network)
                && service_network != socket_network
            {
                return Err("The consumer socket is not on the service network.".into());
            }
        }
        if let Some(group) = consumer
            .event_groups
            .iter()
            .find(|group| !group_ids.contains(group))
        {
            return Err(format!(
                "Event group {group} is not defined by this service instance."
            ));
        }
        consumers.push(SomeIpConsumer {
            ecu,
            socket,
            event_groups: consumer.event_groups.clone(),
        });
    }
    let sd = &edit.sd;
    if let Some(address) = sd
        .multicast_address
        .as_deref()
        .map(str::trim)
        .filter(|address| !address.is_empty())
        && !crate::model::soad::valid_ipv4(address)
    {
        return Err("The SD multicast address is not a valid IPv4 address.".into());
    }
    Ok(SomeIpService {
        id: SomeIpServiceId(u32::MAX),
        name: name.into(),
        network,
        provider,
        service_id: edit.service_id,
        instance_id: edit.instance_id,
        major_version: edit.major_version,
        minor_version: edit.minor_version,
        event_groups,
        methods,
        fields,
        consumers,
        sd: SomeIpSdConfig {
            multicast_address: sd
                .multicast_address
                .as_deref()
                .map(str::trim)
                .filter(|address| !address.is_empty())
                .map(str::to_string),
            multicast_port: sd.multicast_port,
            ttl: sd.ttl,
            initial_delay_min: sd.initial_delay_min,
            initial_delay_max: sd.initial_delay_max,
            repetition_base: sd.repetition_base,
            repetition_max: sd.repetition_max,
            cyclic_offer_delay: sd.cyclic_offer_delay,
        },
    })
}

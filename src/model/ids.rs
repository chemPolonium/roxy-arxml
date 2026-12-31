//! Strongly typed identifiers for every ARXML object the editor stores.
//!
//! The wire format is transparent, so JSON and saved projects still carry plain
//! integers. Inside the model a wrong ID type cannot be compared or assigned by
//! accident.

use serde::{Deserialize, Serialize};

macro_rules! id_type {
    ($name:ident) => {
        #[derive(
            Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(pub u32);

        impl $name {
            /// The sentinel used by flat wire projections for "no object".
            pub const NONE: Self = Self(u32::MAX);

            pub const fn new(id: u32) -> Self {
                Self(id)
            }

            pub const fn get(self) -> u32 {
                self.0
            }

            pub const fn index(self) -> usize {
                self.0 as usize
            }

            pub const fn is_none(self) -> bool {
                self.0 == u32::MAX
            }
        }

        impl From<u32> for $name {
            fn from(id: u32) -> Self {
                Self(id)
            }
        }

        impl From<$name> for u32 {
            fn from(id: $name) -> Self {
                id.0
            }
        }

        impl PartialEq<u32> for $name {
            fn eq(&self, other: &u32) -> bool {
                self.0 == *other
            }
        }

        impl PartialEq<$name> for u32 {
            fn eq(&self, other: &$name) -> bool {
                *self == other.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(out, "{}#{}", stringify!($name), self.0)
            }
        }
    };
}

id_type!(ClusterId);
id_type!(NetworkId);
id_type!(EcuId);
id_type!(FrameId);
id_type!(PduId);
id_type!(IsignalId);
id_type!(SystemSignalId);
id_type!(CompuMethodId);
id_type!(BaseTypeId);
id_type!(UnitId);
id_type!(DataTypeId);
id_type!(ApplicationDataTypeId);
id_type!(ImplementationDataTypeId);
id_type!(DataTypeMapId);
id_type!(SignalGroupId);
id_type!(InterfaceId);
id_type!(DataElementId);
id_type!(EcuNetworkRelationId);
id_type!(EcuVlanMembershipId);
id_type!(FrameEcuRelationId);
id_type!(PduEcuRelationId);
id_type!(SignalEcuRelationId);
id_type!(SignalGroupEcuRelationId);
id_type!(FramePduMappingId);
id_type!(IsignalPduMappingId);
id_type!(ContainedPduMappingId);
id_type!(MultiplexedPduPartId);
id_type!(SecuredPduPayloadId);
id_type!(SecureAuthenticationPropsId);
id_type!(SecureFreshnessPropsId);
id_type!(SignalGroupMemberId);
id_type!(SocketAddressId);
id_type!(SoAdBundleId);
id_type!(GatewayRouteId);
id_type!(SomeIpServiceId);
id_type!(DictionaryTypeId);
id_type!(DictionaryInterfaceId);
id_type!(DictionaryElementId);
id_type!(DictionaryUnitId);
id_type!(DictionaryCompuMethodId);
id_type!(DataConstraintId);
id_type!(ConstantSpecificationId);
id_type!(ParameterId);
id_type!(MappingSetId);
id_type!(SwcComponentId);
id_type!(SwcPortId);
id_type!(SwCompositionId);
id_type!(SwComponentPrototypeId);
id_type!(SwConnectorId);
id_type!(SwcDeploymentId);
id_type!(SystemMappingId);
id_type!(RunnableId);
id_type!(RunnableEventId);
id_type!(DataAccessId);
id_type!(ServerCallPointId);
id_type!(PerInstanceMemoryId);
id_type!(InterRunnableVariableId);
id_type!(ParameterAccessId);
id_type!(BswServiceNeedId);
